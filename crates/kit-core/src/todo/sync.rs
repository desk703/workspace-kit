use super::{Cache, Todo, TodoError as Failure, TodoStatus::*, TodoView, record::unique_id};
use crate::{Change, Language, Result, Revision, Status, TaskId, Workspace, valid_id};
use std::collections::BTreeSet;

/// One consistent snapshot per operation. Implementations must reject stale
/// writes atomically against that snapshot. No implicit retries.
pub trait TodoStore {
    fn identity(&self) -> &str;
    fn ids(&self, workspace: &str) -> Result<Vec<String>>;
    fn get(&self, workspace: &str, id: &str) -> Result<Option<Todo>>;
    fn put(&mut self, todo: &Todo) -> Result<()>;
    fn routes(&self) -> Result<Option<String>> {
        Ok(None)
    }
}

pub enum Action<'a> {
    Publish,
    Claim(&'a str),
    Release,
    Dismiss(&'a str),
    Promote(&'a TaskId, Language),
    Complete {
        result: Option<&'a str>,
        evidence: Option<&'a str>,
    },
}

impl Cache {
    fn plan(&self, action: &Action) -> Result<Todo> {
        let mut next = self.record.clone();
        let m = &mut next.meta;
        match action {
            Action::Publish if m.status == Open => return Ok(next),
            Action::Claim(name) if m.status == Open => {
                m.status = Claimed;
                m.owner = Some(name.to_string());
                m.claim_id = Some(match &self.pending {
                    Some(todo) if todo.meta.status == Claimed => {
                        todo.meta.claim_id.clone().ok_or(Failure::Invalid)?
                    }
                    _ => unique_id()?,
                });
            }
            Action::Release if m.status == Claimed && self.owns() => {
                m.status = Open;
                m.owner = None;
                m.claim_id = None;
            }
            Action::Dismiss(reason) if m.status == Open => {
                m.status = Dismissed;
                m.result = Some(reason.to_string());
            }
            Action::Promote(id, _) if self.owns() && m.status == Claimed => {
                m.status = Linked;
                m.task_ref = Some(id.as_str().into());
            }
            Action::Complete {
                result: None,
                evidence: None,
            } if self.owns() && m.status == Done => return Ok(next),
            Action::Complete { result, evidence } if self.owns() && m.status == Linked => {
                m.status = Done;
                m.result = result.map(str::to_owned);
                m.evidence = evidence.map(str::to_owned);
                if let Some(p) = &self.pending
                    && p.meta.status == Done
                    && result.is_none()
                    && evidence.is_none()
                {
                    return Ok(p.clone());
                }
            }
            _ => return Err(Failure::State.into()),
        }
        m.version = m.version.checked_add(1).ok_or(Failure::Invalid)?;
        next.markdown()?;
        Ok(next)
    }

    fn reconcile(&mut self, remote: Option<Todo>, store: &str) {
        let Some(remote) = remote else {
            self.conflict = self.last_sync.is_some();
            return;
        };
        if !self.record.same_source(&remote) || remote.meta.version < self.record.meta.version {
            self.conflict = true;
        } else if self.pending.as_ref() == Some(&remote) {
            self.accept(remote, store);
        } else if self.pending.is_some() && self.record == remote {
            // The previous attempt never landed. Keep its exact intent for retry.
            self.conflict = false;
        } else if self.pending.as_ref().is_some_and(|p| {
            !matches!(p.meta.status, Claimed | Open)
                || self.last_sync.is_some() && p.meta.status == Open
        }) || (self.owns() && self.record.meta.claim_id != remote.meta.claim_id)
            || (self.record.meta.version == remote.meta.version && self.record != remote)
            || (self.record.meta.task_ref.is_some()
                && self.record.meta.task_ref != remote.meta.task_ref)
        {
            self.conflict = true;
        } else {
            // A competing clone may have won a claim. Adopt its state, never its rights.
            self.accept(remote, store);
        }
    }
}

impl Workspace {
    /// Explicitly refresh this inbox, plus already published outbound records.
    /// Leave unrelated workspaces and drafts alone.
    pub fn pull_todos(&self, store: &dyn TodoStore) -> Result<Vec<TodoView>> {
        let target = self.id().as_str();
        let catalog = crate::routing::snapshot(store.routes()?.as_deref(), store.identity())?;
        self.with_write_lock(|lock| {
            let mut ids: BTreeSet<_> = store.ids(target)?.into_iter().collect();
            for cache in self.caches()? {
                if cache.store.as_deref() == Some(store.identity()) {
                    ids.insert(cache.record.meta.id);
                }
            }
            let mut updates = vec![];
            for id in ids {
                if !valid_id(&id) {
                    return Err(Failure::Invalid.into());
                }
                let cache = match self.cached(&id) {
                    Err(e) if e.missing() => {
                        let record = store.get(target, &id)?.ok_or(Failure::Invalid)?;
                        let mut cache = Cache::draft(record.clone());
                        cache.accept(record, store.identity());
                        cache
                    }
                    Ok(mut cache) => {
                        if cache.store.as_deref() != Some(store.identity()) {
                            return Err(Failure::Stale.into());
                        }
                        let remote = store.get(&cache.record.meta.workspace_id, &id)?;
                        cache.reconcile(remote, store.identity());
                        cache
                    }
                    Err(e) => return Err(e),
                };
                cache.record.markdown()?;
                if cache.record.meta.id != id {
                    return Err(Failure::Invalid.into());
                }
                updates.push(cache);
            }
            self.save_local(crate::routing::CATALOG, &catalog, lock)?;
            for item in &updates {
                item.save(self, lock)?;
            }
            updates.iter().map(|item| item.view(self)).collect()
        })
    }

    // Resolve a previous attempt even if the process stopped between the
    // atomic task rename and writing its local sync intent.
    fn existing_binding(&self, source: &str) -> Result<Option<TaskId>> {
        let mut found = None;
        for area in ["task", "archive"] {
            let scan = self.scan(area);
            if scan.protected || !scan.issues.is_empty() {
                return Err(Failure::Binding.into());
            }
            for name in scan.names {
                let id = TaskId::new(&name)?;
                let (task, _) = self.card(area, &id)?;
                if task.source_todo.as_deref() == Some(source) {
                    self.guide(&format!("{area}/{name}/AGENTS.md"))?;
                    if found.replace(id).is_some() {
                        return Err(Failure::Binding.into());
                    }
                }
            }
        }
        Ok(found)
    }

    /// Keep explicitly approved completion text even when connecting to Git
    /// fails. Delivery still rechecks the actual card and the remote revision.
    pub fn queue_completion(
        &self,
        store: &str,
        id: &str,
        expected: &Revision,
        result: Option<&str>,
        evidence: Option<&str>,
    ) -> Result<()> {
        self.with_write_lock(|lock| {
            let mut cache = self.cached(id)?;
            if cache.record.revision()? != *expected || cache.conflict {
                return Err(Failure::Stale.into());
            }
            if cache.store.as_deref() != Some(store) {
                return Err(Failure::Store.into());
            }
            if cache.record.meta.status == Done
                && cache.owns()
                && result.is_none()
                && evidence.is_none()
            {
                return Ok(());
            }
            let next = cache.plan(&Action::Complete { result, evidence })?;
            let current = self.bound_task(&next)?;
            if current.task.status != Status::Done {
                return Err(Failure::Binding.into());
            }
            // Never silently send a queued report for a subsequently edited card.
            // Supplying reviewed text again explicitly replaces the local report.
            if result.is_none()
                && evidence.is_none()
                && cache
                    .completion_revision
                    .as_deref()
                    .is_some_and(|r| r != current.revision.as_str())
            {
                return Err(Failure::Binding.into());
            }
            cache.completion_revision = Some(current.revision.as_str().to_owned());
            cache.pending = Some(next);
            cache.save(self, lock)
        })
    }

    /// A write is conditional on the cached revision, the remote snapshot,
    /// and (for task operations) the claim held by this particular clone.
    pub fn change_todo(
        &self,
        store: &mut dyn TodoStore,
        id: &str,
        expected: &Revision,
        action: Action,
    ) -> Result<TodoView> {
        self.with_write_lock(|lock| {
            let mut cache = self.cached(id)?;
            let target = &cache.record.meta.workspace_id;
            if cache.record.revision()? != *expected || cache.conflict {
                return Err(Failure::Stale.into());
            }
            if cache
                .store
                .as_deref()
                .is_some_and(|s| s != store.identity())
            {
                return Err(Failure::Store.into());
            }
            if !matches!(action, Action::Publish) {
                if target != self.id().as_str() {
                    return Err(Failure::Target.into());
                }
                if cache.last_sync.is_none() {
                    return Err(Failure::State.into());
                }
            }
            let next = cache.plan(&action)?;
            if cache.pending.as_ref().is_some_and(|p| p != &next) {
                return Err(Failure::Pending.into());
            }
            let remote = store.get(target, id)?;
            let acknowledged = remote.as_ref() == Some(&next);
            let base = cache.last_sync.map(|_| &cache.record);
            if !acknowledged && remote.as_ref() != base {
                cache.conflict = true;
                cache.save(self, lock)?;
                return Err(Failure::Stale.into());
            }
            match &action {
                Action::Publish if !acknowledged => self.check_publish_route(target, store)?,
                Action::Promote(task, lang) => match self.existing_binding(id)? {
                    Some(found) if found != **task => return Err(Failure::Binding.into()),
                    Some(_) => (),
                    None => {
                        let edits = Change {
                            repositories: Some(next.meta.repos.join(",")),
                            ..Default::default()
                        };
                        self.task_editor().create_locked(
                            task,
                            "general",
                            *lang,
                            &edits,
                            Some(&next),
                            lock,
                        )?;
                    }
                },
                Action::Release if self.existing_binding(id)?.is_some() => {
                    return Err(Failure::Binding.into());
                }
                Action::Complete { .. } => {
                    let current = self.bound_task(&next)?;
                    if current.task.status != Status::Done
                        || cache
                            .completion_revision
                            .as_deref()
                            .is_some_and(|r| r != current.revision.as_str())
                        || self.existing_binding(id)?.as_ref().map(TaskId::as_str)
                            != next.meta.task_ref.as_deref()
                    {
                        return Err(Failure::Binding.into());
                    }
                    cache.completion_revision = Some(current.revision.as_str().to_owned());
                }
                _ => (),
            }
            if matches!(action, Action::Claim(_)) {
                cache.held = next.meta.claim_id.clone();
            }
            if !acknowledged {
                cache.pending = Some(next.clone());
                cache.store = Some(store.identity().into());
                cache.save(self, lock)?;
                store.put(&next)?;
            }
            cache.accept(next, store.identity());
            cache.save(self, lock)?;
            cache.view(self)
        })
    }
}
