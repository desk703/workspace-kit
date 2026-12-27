use crate::{Language, VERSION};
use kit_core::{
    Detail, Error, Status, Summary, Task, Template, TemplateLanguage, View, Warning, Workspace,
};
use serde_json::{Value, json};

pub(crate) struct Output<'a> {
    pub(crate) ws: &'a Workspace,
    pub(crate) lang: Language,
    pub(crate) json: bool,
}

impl Output<'_> {
    pub(crate) fn envelope(&self, result: Value) -> Value {
        json!({"schemaVersion":2,"version":VERSION,"workspace":self.ws.name(),
            "workspaceId":self.ws.id().as_str(),"root":self.ws.root(),"result":result})
    }
    pub(crate) fn send(&self, result: Value) -> String {
        format!("{}\n", self.envelope(result))
    }
    pub(crate) fn task(&self, task: Task) -> String {
        if self.json {
            self.send(json!(task))
        } else {
            format!("{}\n", self.task_header(&task).join("\n"))
        }
    }

    pub(crate) fn templates(&self, kind: &str, lang: TemplateLanguage) -> Result<String, Error> {
        let header = |t: &Template| format!("{} {} {}\n", t.kind, t.source, t.description);
        if kind.is_empty() {
            let items = self.ws.templates(lang)?;
            return Ok(if self.json {
                self.send(json!(items))
            } else if items.is_empty() {
                self.lang.text("No entries\n", "暂无条目\n").to_owned()
            } else {
                items.iter().map(header).collect()
            });
        }
        let t = self.ws.template(kind, lang)?;
        Ok(if self.json {
            self.send(json!(t))
        } else {
            format!(
                "{}{} {}\n{}\n{}\n",
                header(&t),
                t.directories.join(" "),
                t.files.join(" "),
                t.instructions,
                t.card
            )
        })
    }

    fn warnings(&self, warnings: &[Warning]) -> Vec<String> {
        let l = |en, zh| self.lang.text(en, zh);
        warnings.iter().map(|w|match w {
            Warning::Ambiguous=>l("Incomplete or ambiguous summary. Read the original card before acting.","摘要不完整或有歧义，操作前请核对原卡。"),
            Warning::Authorization=>l("Authorization unconfirmed. Read TASK.md and confirm scope before acting.","授权尚未确认，请读取 TASK.md 并在行动前确认范围。"),
            Warning::MissingCurrent=>l("No Current work section. Check the baseline, evidence, decisions, and retests before handing off.","缺少本轮工作段，交接前核对基线、证据、决定与复测项。"),
            Warning::MissingNext=>l("No next step confirmed. Check the original card.","未确认下一步，请核对原卡。"),
            Warning::Access(message)=>return message.clone(),
            Warning::SkippedCapabilities=>l("Some capabilities were skipped. Run wk check.","部分能力已跳过，请运行 wk check。"),
        }.to_owned()).collect()
    }
    pub(crate) fn task_header(&self, t: &Task) -> Vec<String> {
        let l = |en, zh| self.lang.text(en, zh);
        let mut lines = vec![format!(
            "[{}] {} · {} ({})  {}",
            t.status.text(self.lang.chinese()),
            t.id.as_str(),
            t.title,
            t.kind,
            t.path
        )];
        if let Some(parent) = &t.parent_id {
            lines.push(format!("{} {}", l("Parent", "父任务"), parent.as_str()));
        }
        if !t.domain.is_empty() || !t.related_domains.is_empty() {
            lines.push(format!(
                "{} {} {}",
                l("Domains", "领域"),
                t.domain,
                t.related_domains.join(", ")
            ));
        }
        if !t.owner.is_empty() {
            lines.push(format!("{} {}", l("Owner", "负责人"), t.owner));
        }
        if !t.next.is_empty() {
            lines.push(format!("{} {}", l("Next", "下一步"), t.next));
        }
        lines
    }
    fn task_lines(&self, detail: &Detail, summary: Option<&Summary>, startup: bool) -> Vec<String> {
        let l = |en, zh| self.lang.text(en, zh);
        let t = &detail.task;
        let mut lines = self.task_header(t);
        lines.push(format!(
            "{} {}",
            l("Revision", "版本"),
            detail.revision.as_str()
        ));
        if startup && t.next.is_empty() {
            lines.push(l("Next unconfirmed", "下一步尚未确认").into());
        }
        if let Some(s) = summary {
            for (label, text) in [
                (l("Goal", "目标"), &s.goal),
                (l("Scope and authorization", "范围与授权"), &s.authorization),
                (l("Current work", "本轮工作"), &s.current),
            ] {
                let value = if text.is_empty() {
                    l("Unconfirmed", "尚未确认")
                } else {
                    text
                };
                lines.push(format!("{label} {value}"));
            }
        }
        lines
    }
    pub(crate) fn start(&self, view: View) -> Result<String, Error> {
        let l = |en, zh| self.lang.text(en, zh);
        let warnings = self.warnings(&view.warnings);
        let commands = self.commands(&view);
        if self.json {
            let mut v = json!({"scope":view.scope,"location":self.ws.location(),"rules":view.rules,
                "entries":view.entries,"commands":commands});
            if let Some((detail, summary)) = &view.task {
                v["task"] = json!(detail.task);
                v["revision"] = json!(detail.revision);
                fields(&mut v, summary);
            }
            if !view.repositories.is_empty() {
                v["repositories"] = Value::Array(
                    view.repositories
                        .iter()
                        .map(|repo| self.repo_json(repo))
                        .collect(),
                );
            }
            if !view.capabilities.is_empty() {
                v["capabilities"] = json!(view.capabilities);
            }
            if !warnings.is_empty() {
                v["warnings"] = json!(warnings);
            }
            if view.more {
                v["moreCapabilities"] = json!(true);
            }
            return Ok(self.send(v));
        }
        let mut lines = vec![
            format!(
                "wk {VERSION} · {} {} · {}",
                self.ws.name(),
                self.ws.id().as_str(),
                self.ws.root().display()
            ),
            format!(
                "{} {} {}",
                l("Scope", "范围"),
                view.scope,
                self.ws.location()
            ),
        ];
        if let Some((detail, summary)) = &view.task {
            lines.extend(self.task_lines(detail, Some(summary), true));
        }
        for repo in &view.repositories {
            lines.push(self.repo_line(repo));
        }
        for path in &view.rules {
            lines.push(format!("{} {path}", l("Guide", "指引")));
        }
        for path in &view.entries {
            lines.push(format!("   {path}"));
        }
        lines.extend(view.capabilities.iter().map(|c| self.capability(c)));
        if view.more {
            lines.push(
                l(
                    "More capabilities available via wk find",
                    "使用 wk find 查看更多能力",
                )
                .into(),
            );
        }
        lines.extend(warnings.iter().map(|w| format!("! {w}")));
        lines.push(commands.join("  ·  "));
        Ok(format!("{}\n", lines.join("\n")))
    }
    pub(crate) fn detail(&self, d: Detail, handoff: bool) -> Result<String, Error> {
        let mut result =
            json!({"schemaVersion":2,"root":self.ws.root(),"task":d.task,"revision":d.revision});
        if !handoff {
            if let Some(body) = d.body {
                if !self.json {
                    return Ok(body);
                }
                result["body"] = Value::String(body);
            } else if !self.json {
                return Ok(format!("{}\n", self.task_lines(&d, None, false).join("\n")));
            }
            return Ok(self.send(result));
        }
        let mut summary = d.summary()?;
        if summary.current.is_empty() {
            summary.warnings.push(Warning::MissingCurrent);
        }
        if d.task.next.is_empty() && d.task.status != Status::Done {
            summary.warnings.push(Warning::MissingNext);
        }
        let warnings = self.warnings(&summary.warnings);
        let l = |en, zh| self.lang.text(en, zh);
        let handoff = [
            l(
                "Check the inputs, versions, and excluded alternatives. Keep the agreed scope and reconfirm permissions.",
                "核对起始输入、版本及排除的候选。保留已确认范围，重新核实操作授权。",
            ),
            l(
                "Share the original feedback, reproduction steps, candidates, and evidence. Provide a separate link for materials in local/ when switching machines.",
                "交接原反馈、复现条件、候选与证据。local/ 仅为本机路径，跨机需另给取件引用。",
            ),
            l(
                "Record testing, approval, receipt, integration, and release separately. List what remains unverified, who takes over, and the next step.",
                "分别确认实测、人工认可、接收、集成与发布。列出未验证项、接收人和下一步。",
            ),
        ];
        if self.json {
            fields(&mut result, &summary);
            if !summary.header.is_empty() {
                result["header"] = json!(summary.header);
            }
            if !summary.sections.is_empty() {
                result["sections"] = json!(summary.sections);
            }
            if !summary.related.is_empty() {
                result["related"] = json!(summary.related);
            }
            if !warnings.is_empty() {
                result["warnings"] = json!(warnings);
            }
            result["handoff"] = json!(handoff);
            return Ok(self.send(result));
        }
        let mut lines = self.task_lines(&d, Some(&summary), false);
        lines.extend(summary.related);
        lines.extend(handoff.iter().map(|s| format!("- {s}")));
        lines.extend(warnings.iter().map(|w| format!("! {w}")));
        Ok(format!("{}\n", lines.join("\n")))
    }
}

fn fields(v: &mut Value, s: &Summary) {
    v["authorization"] = json!(s.authorization);
    v["goal"] = json!(s.goal);
    v["current"] = json!(s.current);
}
