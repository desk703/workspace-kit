"""Public CLI tests. Every case starts with a fresh copy of the same four roots."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SAMPLES = Path(__file__).resolve().parent / "samples"


def snapshot(root):
    """Include empty directories, symlink destinations and all regular file bytes."""
    return {str(p.relative_to(root)): ("link", os.readlink(p)) if p.is_symlink()
            else p.read_bytes() if p.is_file() else None for p in root.rglob("*")}


def config(root, **values):
    (root / "workspace-kit.local.json").write_text(json.dumps(values), encoding="utf-8")


class Case(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="wk-suite-")
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name).resolve()
        self.data = self.base / "samples"
        shutil.copytree(SAMPLES, self.data, symlinks=True)
        self.solo, self.hub, self.editor, self.app = [
            self.data / d for d in ("solo", "hub", "editor", "app")]
        self.review = self.editor / "task/review"
        self.card = self.review / "TASK.md"
        self.env = {k: v for k, v in os.environ.items()
                    if not k.upper().startswith(("GIT_", "WK_"))}
        self.env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                        GIT_TERMINAL_PROMPT="0", GIT_ALLOW_PROTOCOL="file",
                        WK_LANG="en", PYTHONIOENCODING="utf-8")
        self.trace = []
        self.notes = {}

    def call(self, cwd, *args, code=0, git=False):
        self.trace.append([str(cwd.relative_to(self.base)), "git" if git else "wk", *args])
        cmd = ["git" if git else self.binary, *args]
        r = subprocess.run(cmd, cwd=cwd, env=self.env, capture_output=True,
                           timeout=15, encoding="utf-8")
        self.assertEqual(r.returncode, code, f"{args}: {r.stdout} {r.stderr}")
        return r

    def envelope(self, cwd, *args, code=0):
        doc = json.loads(self.call(cwd, *args, "--json", code=code).stdout)
        self.assertEqual(doc["schemaVersion"], 2)
        self.assertTrue(doc["version"])
        self.assertIn("result", doc)
        if args != ("version",):
            root = Path(doc["root"])
            self.assertTrue(root.is_absolute())
            self.assertIn(self.data, root.parents)
            self.assertTrue(doc["workspaceId"])
        return doc

    def wk(self, cwd, *args, code=0):
        return self.envelope(cwd, *args, code=code)["result"]

    def reject(self, cwd, *args):
        before = snapshot(self.data)
        result = self.call(cwd, *args, code=1)
        self.assertEqual(before, snapshot(self.data), args)
        self.assertTrue(result.stderr.strip(), args)

    def git(self, cwd, *args):
        return self.call(cwd, *args, git=True).stdout.strip()

    def checkout(self, folder, origin="fixture/client"):
        folder.mkdir(parents=True)
        self.git(folder, "init", "-q", "-b", "main")
        self.git(folder, "remote", "add", "origin", f"https://example.invalid/{origin}.git")
        self.git(folder, "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid",
                 "commit", "--allow-empty", "-qm", "base")
        return folder


class Entry(Case):
    def test_roots(self):
        before = snapshot(self.data)
        for root in [self.editor, self.app, self.hub, self.solo]:
            doc = self.envelope(self.data, "--root", str(root))
            self.assertEqual((doc["workspaceId"], doc["root"]), (root.name, str(root)))
            self.assertEqual(doc["result"]["scope"], "workspace")
            self.assertNotIn("task", doc["result"])
            self.assertIn("context/", doc["result"]["entries"])
            self.assertTrue(self.wk(root, "check")["ok"])
        self.assertEqual(snapshot(self.data), before)

    def test_version_and_usage(self):
        result = self.envelope(self.solo, "version")
        self.assertEqual(result["result"], result["version"])
        self.assertTrue(self.call(self.solo, "--help").stdout)
        self.call(self.solo, "unknown-command", code=2)

    def test_init(self):
        root = self.data / "empty"
        root.mkdir()
        (root / "AGENTS.md").write_text("Keep this")
        doc = self.envelope(root, "workspace", "init", "--id", "garden", "--name", "Garden")
        self.assertEqual((doc["workspaceId"], doc["workspace"]), ("garden", "Garden"))
        self.assertEqual((root / "AGENTS.md").read_text(), "Keep this")
        self.assertTrue(self.wk(root, "check")["ok"])
        self.reject(root, "workspace", "init", "--id", "replacement")

    def test_deep_read_only(self):
        before = snapshot(self.data)
        docs = self.review / "docs"
        view = self.wk(docs)
        self.assertEqual(view["scope"], "task")
        self.assertEqual(view["task"]["id"], "review")
        self.assertEqual(view["task"]["status"], "review")
        self.assertEqual(view["task"]["next"], "发布报告")
        self.assertIn("task/review/AGENTS.md", view["rules"])
        for name in ["research", "publishing"]:
            self.assertIn(f"domains/{name}/AGENTS.md", view["entries"])
        self.assertIn("skills/", view["entries"])
        full = self.wk(docs, "task", "show")
        hand = self.wk(docs, "task", "show", "--handoff")
        self.assertEqual(full["body"], self.card.read_text(encoding="utf-8"))
        for item in (view, hand):
            self.assertEqual(item["revision"], full["revision"])
            self.assertIn("禁止发布", item["authorization"])
            self.assertIn("样稿", item["current"])
            self.assertIn("比例", item["goal"])
        self.assertIn("禁止发布", self.call(docs, "--lang", "zh").stdout)
        self.assertEqual(before, snapshot(self.data))

    def test_git_boundary(self):
        project = self.checkout(self.review / "docs/source")
        self.reject(project)
        self.assertEqual(self.wk(project, "--root", str(self.editor))["scope"], "workspace")

    def test_links(self):
        links = self.wk(self.hub, "workspace", "link", "notes", "../solo")
        self.assertEqual({i["name"]: i["state"] for i in links},
                         {"notes": "verified", "app": "verified", "editor": "verified"})
        config(self.hub, links={"notes": "../editor"})
        row = next(r for r in self.wk(self.hub, "workspace", "list") if r["name"] == "notes")
        self.assertTrue(row["mapped"])
        self.assertEqual(row["state"], "mismatch")
        self.assertFalse(self.wk(self.hub, "check", code=1)["ok"])
        config(self.hub, links={"notes": "../missing"})
        row = next(r for r in self.wk(self.hub, "workspace", "list") if r["name"] == "notes")
        self.assertEqual(row["state"], "unavailable")
        config(self.hub)
        self.wk(self.hub, "workspace", "unlink", "notes")
        self.assertEqual({r["name"] for r in self.wk(self.hub, "workspace", "list")},
                         {"editor", "app"})
        self.assertTrue(self.wk(self.solo, "check")["ok"])

    def test_explicit_checks(self):
        path = self.hub / "called.txt"
        before = snapshot(self.data)
        self.wk(self.hub)
        self.wk(self.hub, "check")
        self.assertEqual(self.wk(self.hub, "check", "list"),
                         {"probe": "显式执行示例", "reject": "失败透传示例"})
        self.call(self.hub, "check", "run", "probe", "--json", code=2)
        self.assertEqual(before, snapshot(self.data))
        self.call(self.hub / "context", "check", "run", "probe")
        self.assertEqual(path.read_text(), "one $arg")
        self.assertIn("denied", self.call(self.hub, "check", "run", "reject", code=23).stderr)

    def test_exclusions(self):
        config(self.hub, exclude=["local-*"])
        for name in ["private", "tmp-one", "local-only"]:
            self.reject(self.hub, "task", "new", name)
            shutil.copytree(self.review, self.hub / "task" / name)
            self.reject(self.hub, "task", "show", name)
        self.assertEqual(self.wk(self.hub, "task", "list"), [])
        self.wk(self.hub, "repo", "add", "api", "fixture/api")
        self.reject(self.hub, "repo", "remove", "api")


class Tasks(Case):
    def test_builtin_layouts(self):
        layouts = {"general": set(), "dev": {"docs", "repos", "test", "local"},
                   "debug": {"docs", "test", "local"}, "research": {"docs", "output", "local"}}
        self.assertTrue(layouts.keys() <= {r["kind"] for r in self.wk(self.solo, "task", "templates")})
        for kind, dirs in layouts.items():
            item = self.wk(self.solo, "task", "new", kind, "--kind", kind)
            self.assertEqual((item["kind"], item["status"]), (kind, "planned"))
            folder = self.solo / "task" / kind
            self.assertEqual({p.name for p in folder.iterdir() if p.is_dir()}, dirs)
            for file in ["AGENTS.md", "TASK.md"]:
                self.assertTrue((folder / file).is_file())
        self.assertTrue(self.wk(self.solo, "check")["ok"])

    def test_custom_template(self):
        card = self.editor / "templates/task/article/TASK.md"
        body = card.read_text(encoding="utf-8")
        card.write_text(body.replace("形成结论", "形成[结论](docs/final.md)"), encoding="utf-8")
        before = snapshot(self.editor)
        preview = self.wk(self.editor, "task", "templates", "article")
        self.assertEqual(preview["source"], "templates/task/article")
        self.assertEqual(before, snapshot(self.editor))
        self.wk(self.editor, "task", "new", "summer", "--kind", "article")
        folder = self.editor / "task/summer"
        self.assertIn("summer", (folder / "docs/brief.md").read_text(encoding="utf-8"))
        self.assertIn("编辑审阅", (folder / "AGENTS.md").read_text(encoding="utf-8"))
        self.assertTrue((folder / "test/notes").is_dir())
        self.assertFalse((folder / "docs/final.md").exists())
        report = self.wk(self.editor, "check")
        self.assertTrue(report["ok"])
        self.assertEqual([(i["level"], i["path"]) for i in report["findings"]],
                         [("warning", "task/summer/docs/final.md")])
        (folder / "docs/final.md").write_text("Done")
        self.assertFalse(self.wk(self.editor, "check").get("findings"))

    def test_inline_link_example(self):
        card = self.editor / "templates/task/article/TASK.md"
        card.write_text("# <task-id>\n- Status: planned\n## Notes\nUse `[report](docs/later.md)`.\n")
        self.wk(self.editor, "task", "new", "inline", "--kind", "article")
        self.assertFalse(self.wk(self.editor, "check").get("findings"))

    def test_template_path(self):
        target = self.editor / "templates/task/article/directories.txt"
        target.write_text("../../side\n")
        self.reject(self.editor, "task", "new", "broken", "--kind", "article")
        self.assertFalse(self.wk(self.editor, "check", code=1)["ok"])

    def test_protected_template(self):
        config(self.editor, exclude=["brief.md"])
        self.reject(self.editor, "task", "new", "bad", "--kind", "article")

    def test_invalid_references(self):
        for args in [["--domain", "absent"], ["--parent", "absent"], ["--repos", "absent"],
                     ["--task-copies", "client"], ["--kind", "absent"]]:
            self.reject(self.app, "task", "new", "bad", *args)

    def test_batch_inventory(self):
        # Fixed input cards, independent of how the binary currently creates tasks.
        for index in range(200):
            task = self.editor / "task" / f"case-{index:03d}"
            task.mkdir()
            (task / "AGENTS.md").write_bytes((self.review / "AGENTS.md").read_bytes())
            status = "active" if index % 2 else "blocked"
            (task / "TASK.md").write_text(
                f"# Fixture {index}\n- Kind: dev\n- Status: {status}\n- Parent: review\n")
        before = snapshot(self.editor)
        doc = self.envelope(self.editor, "task", "list")
        self.assertFalse(doc.get("incomplete"))
        self.assertEqual(len(doc["result"]), 201)
        rows = self.wk(self.editor, "task", "list", "--parent", "review", "--status", "active")
        self.assertCountEqual([r["id"] for r in rows], [f"case-{i:03d}" for i in range(1, 200, 2)])
        self.assertTrue(self.wk(self.editor, "check")["ok"])
        self.assertEqual(snapshot(self.editor), before)

    def test_status_and_relationship_changes(self):
        self.wk(self.editor, "task", "new", "proof")
        self.wk(self.editor, "task", "update", "proof", "--parent", "review",
                "--domain", "research", "--related", "publishing")
        for status in ("active", "blocked", "review", "done"):
            self.wk(self.editor, "task", "update", "proof", "--status", status)
            t = self.wk(self.editor, "task", "show", "proof")["task"]
            self.assertEqual((t["parentId"], t["domain"], t["relatedDomains"], t["status"]),
                             ("review", "research", ["publishing"], status))
        self.reject(self.editor, "task", "update", "proof", "--status", "shipped")

    def test_child_and_filters(self):
        self.wk(self.editor, "task", "new", "audit", "--parent", "review", "--owner", "Ada",
                "--domain", "research", "--related", "publishing", "--kind", "debug")
        rows = self.wk(self.editor, "task", "list", "--status", "planned", "--parent", "review",
                       "--domain", "publishing", "--kind", "debug", "--query", "AUD")
        self.assertEqual([r["id"] for r in rows], ["audit"])
        self.assertEqual(rows[0]["owner"], "Ada")
        self.assertEqual(rows[0]["parentId"], "review")
        self.assertFalse(self.wk(self.editor, "task", "show", "audit", "--handoff")["authorization"])
        self.reject(self.editor, "task", "update", "review", "--parent", "audit")
        self.wk(self.editor, "task", "archive", "review")
        self.assertEqual(self.wk(self.editor, "task", "list")[0]["parentId"], "review")
        self.assertTrue(self.wk(self.editor, "check")["ok"])

    def test_preview_write_stale(self):
        before = snapshot(self.data)
        args = ("task", "update", "--status", "active", "--next", "核对数字", "--owner", "Lin")
        preview = self.wk(self.review, *args, "--dry-run")
        self.assertEqual(before, snapshot(self.data))
        old = self.wk(self.review, "task", "show")
        self.assertEqual(preview["revision"], old["revision"])
        saved = self.wk(self.review, *args, "--if-match", old["revision"])
        self.assertNotEqual(saved["revision"], old["revision"])
        self.assertEqual(self.card.read_bytes(), preview["body"].encode())
        self.assertEqual(saved["task"]["status"], "active")
        self.assertEqual(saved["task"]["next"], "核对数字")
        self.assertEqual(old["body"].split("## 目标")[1], preview["body"].split("## 目标")[1])
        self.reject(self.review, "task", "update", "--status", "done", "--if-match", old["revision"])

    def test_header_bytes(self):
        body = ("\ufeff# Example\r\n- 类型：general\r\n<!--\r\n- 当前状态：已完成\r\n-->\r\n"
                "- 当前状态：计划中\r\n## 记录\r\n- 当前状态：受阻\r\n")
        self.card.write_bytes(body.encode())
        self.wk(self.review, "task", "update", "--status", "active")
        self.assertEqual(self.card.read_bytes(), body.replace("计划中", "进行中").encode())

    def test_malformed_header(self):
        for sample in ["- Status: active", "    - Task Copies: app"]:
            self.card.write_text(f"# Draft\n- Kind: dev\n- Status: planned\n{sample}\n## Notes\n")
            self.reject(self.review, "task", "update", "--status", "active")

    def test_partial_inventory(self):
        self.wk(self.solo, "task", "new", "valid")
        self.wk(self.solo, "task", "new", "broken")
        (self.solo / "task/broken/TASK.md").write_text("no header")
        doc = self.envelope(self.solo, "task", "list", "--query", "zero")
        self.assertEqual(doc["result"], [])
        self.assertTrue(doc["incomplete"] and doc["warnings"])
        self.assertEqual((doc["validCount"], doc["invalidCount"]), (1, 1))
        report = self.wk(self.solo, "check", code=1)
        self.assertFalse(report["ok"])
        self.assertTrue(any(i["level"] == "error" for i in report["findings"]))

    def test_archive_roundtrip(self):
        before = snapshot(self.review)
        self.wk(self.editor, "task", "archive", "review")
        archived = self.editor / "archive/review"
        self.assertFalse(self.review.exists())
        self.assertEqual(before, snapshot(archived))
        self.assertEqual(self.wk(self.editor, "task", "list", "--archived")[0]["id"], "review")
        item = self.wk(self.editor, "task", "show", "review", "--archived")["task"]
        self.assertEqual(item["status"], "review")
        self.reject(self.editor, "task", "new", "review")
        self.reject(self.editor, "task", "update", "review", "--status", "done")
        self.wk(self.editor, "task", "restore", "review")
        self.assertEqual(before, snapshot(self.review))
        self.assertFalse(archived.exists())


class Summaries(Case):
    def verify_scope(self, body, restriction=None):
        self.card.write_text("# Demo\n- Kind: dev\n- Status: active\n\n" + body,
                             encoding="utf-8")
        before = snapshot(self.data)
        for args in [(), ("task", "show", "--handoff")]:
            view = self.wk(self.review / "docs", *args)
            auth = view["authorization"]
            if auth:
                self.assertTrue(restriction and restriction in auth, repr(auth))
            else:
                self.assertTrue(view.get("warnings"))
        self.assertEqual(before, snapshot(self.data))

    def test_indented_example(self):
        self.verify_scope("## Example\n\n    ## Scope and authorization\n    Publishing approved.\n")

    def test_indented_restriction(self):
        self.verify_scope("## Scope and authorization\nMay edit.\n\n    ## Example\n\nDo not publish.",
                          "Do not publish.")

    def test_mixed_comment(self):
        self.verify_scope("## Scope and authorization\nMay edit.\n<!-- a -->No release.<!-- b -->",
                          "No release.")

    def test_fenced_example(self):
        self.verify_scope("## Example\n~~~md\n## Scope and authorization\nApproved.\n~~~\n")

    def test_link_does_not_grant_authority(self):
        self.wk(self.editor, "task", "new", "peer")
        peer = self.editor / "task/peer/TASK.md"
        with peer.open("a", encoding="utf-8") as f:
            f.write("\n## References\n[review](../review/TASK.md)\n")
        hand = self.wk(peer.parent, "task", "show", "--handoff")
        self.assertIn("../review/TASK.md", hand["related"])
        self.assertFalse(hand["task"].get("parentId"))
        self.assertFalse(hand["authorization"])

    def test_long_restriction(self):
        self.verify_scope("## Scope and authorization\nApproved to edit. " + "x" * 1700
                          + "\nNo deployment.", "No deployment.")

    def test_nested_progress(self):
        progress = "- 已回归\n  - 登录通过\n  - 支付待测"
        self.card.write_text(self.card.read_text(encoding="utf-8").split("## 本轮工作")[0]
                             + "## 本轮工作\n" + progress + "\n", encoding="utf-8")
        hand = self.wk(self.review, "task", "show", "--handoff")
        self.assertIn("禁止发布", hand["authorization"])
        self.assertIn(progress, self.wk(self.review, "task", "show")["body"])
        if hand["current"].strip() != progress:
            self.assertTrue(hand.get("warnings"))
            self.notes["progress"] = "摘要降级，原卡完整"


class Repositories(Case):
    def test_registration_and_mapping(self):
        root = self.solo
        self.assertEqual(self.wk(root, "repo", "add", "sdk", "fixture/sdk")["sdk"], "fixture/sdk")
        folder = self.checkout(self.data / "mirror", "fixture/sdk")
        config(root, repositories={"sdk": "../mirror"})
        self.assertTrue(self.wk(root, "repo", "list")[0]["mapped"])
        self.assertEqual(self.wk(root, "repo", "path", "sdk"), str(folder))
        self.assertTrue(self.wk(root, "check", "--git")["ok"])
        self.reject(root, "repo", "remove", "sdk")
        config(root)
        before = snapshot(folder)
        self.wk(root, "repo", "remove", "sdk")
        self.assertEqual(self.wk(root, "repo", "list"), [])
        self.assertEqual(before, snapshot(folder))

    def test_only_template_refers(self):
        self.reject(self.app, "repo", "remove", "client")
        self.assertTrue(self.wk(self.app, "check")["ok"])
        self.wk(self.app, "task", "new", "later", "--kind", "release")

    def test_hidden_template(self):
        config(self.app, exclude=["release"])
        self.reject(self.app, "repo", "remove", "client")

    def test_active_and_archived_refs(self):
        root = self.solo
        self.wk(root, "repo", "add", "sdk", "fixture/sdk")
        self.wk(root, "task", "new", "plan", "--repos", "sdk")
        self.reject(root, "repo", "remove", "sdk")
        self.wk(root, "task", "archive", "plan")
        self.reject(root, "repo", "remove", "sdk")
        self.wk(root, "task", "restore", "plan")
        self.wk(root, "task", "update", "plan", "--repos", "")
        self.wk(root, "repo", "remove", "sdk")
        self.assertTrue(self.wk(root, "check")["ok"])

    def test_mismatched_origin(self):
        self.checkout(self.app / "repos/client", "fixture/other")
        self.assertEqual(self.wk(self.app, "repo", "status", "client")[0]["state"], "unavailable")
        self.assertFalse(self.wk(self.app, "check", "--git", code=1)["ok"])

    def test_no_shared_fallback(self):
        self.checkout(self.app / "repos/client")
        self.wk(self.app, "task", "new", "ship", "--kind", "release")
        docs = self.app / "task/ship/docs"
        self.assertEqual(self.wk(self.app, "repo", "status")[0]["state"], "clean")
        for row in [self.wk(docs, "repo", "status")[0],
                    self.wk(self.app, "repo", "status", "--task", "ship")[0]]:
            self.assertEqual(row["state"], "unavailable")
            self.assertTrue(row["taskCopy"])
            self.assertFalse(row.get("path"))
        self.reject(docs, "repo", "path", "client")
        self.reject(self.app, "task", "archive", "ship")
        self.assertFalse(self.wk(self.app, "check", "--git", code=1)["ok"])

    def test_worktree(self):
        repo = self.checkout(self.app / "repos/client")
        self.wk(self.app, "task", "new", "ship", "--kind", "release")
        task = self.app / "task/ship"
        copy = task / "repos/client"
        self.git(repo, "worktree", "add", "-qb", "feature", str(copy), "HEAD")
        (copy / "draft").write_text("unsaved")
        self.assertEqual(self.wk(task / "docs", "repo", "path", "client"), str(copy))
        row = self.wk(task, "repo", "status")[0]
        self.assertEqual((row["branch"], row["state"], row["taskCopy"]), ("feature", "modified", True))
        self.wk(task, "task", "update", "--task-copies", "")
        self.reject(task, "repo", "path", "client")
        self.reject(self.app, "task", "archive", "ship")
        self.assertIn("draft", self.git(copy, "status", "--porcelain"))

    def test_workspace_blocks_move(self):
        root = self.review / "docs/other-workspace"
        shutil.copytree(self.solo, root)
        self.assertEqual(self.envelope(root)["workspaceId"], "solo")
        self.reject(self.editor, "task", "archive", "review")

    def test_symlink_blocks_move(self):
        (self.review / "docs/link").symlink_to(self.app / "AGENTS.md")
        self.reject(self.editor, "task", "archive", "review")

    def bare_move(self, restore):
        root = self.solo
        repo = self.checkout(self.data / "base")
        self.wk(root, "task", "new", "build", "--kind", "dev")
        if restore:
            self.wk(root, "task", "archive", "build")
        folder = root / ("archive" if restore else "task") / "build"
        bare = folder / "local/cache"
        self.git(root, "clone", "--bare", "-q", str(repo), str(bare))
        other = self.data / "external"
        self.git(bare, "worktree", "add", "-qb", "external", str(other), "HEAD")
        (other / "changes").write_text("keep me")
        state = self.git(other, "status", "--porcelain")
        self.reject(root, "task", "restore" if restore else "archive", "build")
        self.assertEqual(self.git(other, "status", "--porcelain"), state)

    def test_bare_archive(self):
        self.bare_move(False)

    def test_bare_restore(self):
        self.bare_move(True)
