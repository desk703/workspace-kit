package workspace

import (
	"errors"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// Keep generated ignore rules and Git verification in sync.
var localPatterns = []string{localFile, "local/", "repos/", "task/*/local/", "task/*/repos/", "archive/*/local/", "archive/*/repos/"}

// Only --git inspects the index. Probe ignore rules without creating files or
// traversing local data. Report the affected boundary, never private filenames.
func (w *Workspace) checkLocal(v *Validation) {
	l := w.Language.Text
	failed := v.reporter(w, "local.git", l("Verify the Git worktree and index, then rerun wk check --git.", "核对 Git 工作树和索引后重新运行 wk check --git。"))
	skipped := func(reason string) {
		v.Findings = append(v.Findings, Finding{"warning", ".git", reason, "local.skipped",
			l("Verify local isolation in an authorized Git worktree.", "请在获准检查的 Git 工作树中核对本机数据隔离。")})
	}
	if w.excluded(".git") {
		skipped(l("Local isolation not checked because .git is excluded", ".git 已排除，未检查本机数据隔离"))
		return
	}
	for dir := w.Root(); ; dir = filepath.Dir(dir) {
		marker := filepath.Join(dir, ".git")
		info, err := os.Lstat(marker)
		if err == nil {
			if !info.IsDir() && (!info.Mode().IsRegular() || !w.linkedWorktree(marker, info)) {
				failed(".git", errors.New(l("Unverified worktree marker", "工作树登记未通过验证")))
				return
			}
			break
		}
		if !errors.Is(err, fs.ErrNotExist) {
			failed(".git", err)
			return
		}
		if dir == filepath.Dir(dir) {
			skipped(l("No Git worktree found. Local isolation not checked.", "没有找到 Git 工作树，未检查本机数据隔离。"))
			return
		}
	}
	repo := Repository{Path: w.Root()}
	var probes, specs []string
	for _, p := range localPatterns {
		probes = append(probes, strings.Replace(p, "*", "wk-check", 1))
		specs = append(specs, ":(glob)"+strings.TrimSuffix(p, "/"))
		if p != localFile {
			specs = append(specs, ":(glob)"+p+"**")
		}
	}
	// Probe both future tasks and overrides on existing task paths.
	for _, dir := range []string{"task", "archive"} {
		ids, _, _ := w.scanDirs(dir)
		for _, id := range ids {
			for _, sub := range []string{"local/", "repos/"} {
				p := dir + "/" + id + "/" + sub
				if !w.excluded(p) {
					probes = append(probes, p)
				}
			}
		}
	}
	cmd := repo.gitCommand(append([]string{"ls-files", "-z", "--cached", "--"}, specs...)...)
	data, err := cmd.Output()
	if err != nil {
		failed(".git", err)
		return
	}
	tracked := map[string]bool{}
	for name := range strings.SplitSeq(string(data), "\x00") {
		if name == "" {
			continue
		}
		parts := strings.SplitN(name, "/", 4)
		key := parts[0]
		if len(parts) >= 3 && (key == "task" || key == "archive") {
			key += "/*/" + parts[2]
		}
		if key != localFile {
			key += "/"
		}
		tracked[key] = true
	}
	cmd = repo.gitCommand("check-ignore", "--no-index", "-z", "--stdin")
	cmd.Stdin = strings.NewReader(strings.Join(probes, "\x00") + "\x00")
	data, err = cmd.Output()
	var exit *exec.ExitError
	if err != nil && !(errors.As(err, &exit) && exit.ExitCode() == 1) {
		failed(".gitignore", err)
		return
	}
	ignored := map[string]bool{}
	for name := range strings.SplitSeq(string(data), "\x00") {
		ignored[name] = true
	}
	for i, probe := range probes {
		p := probe
		if i < len(localPatterns) {
			p = localPatterns[i]
		}
		if tracked[p] {
			v.Findings = append(v.Findings, Finding{"error", p, l("Git tracks local data", "Git 已跟踪本机数据"), "local.tracked", l("Review the index privately. Obtain approval before untracking files and keep local copies.", "私下核对索引，取得授权后再取消跟踪，保留本机副本。")})
		}
		if !ignored[probe] {
			// Avoid repeating a missing general rule once for every task.
			if i >= len(localPatterns) {
				parts := strings.Split(probe, "/")
				if !ignored[parts[0]+"/wk-check/"+parts[2]+"/"] {
					continue
				}
			}
			v.Findings = append(v.Findings, Finding{"warning", p, l("Local path is not ignored", "本机路径未被忽略"), "local.ignore", l("Review .gitignore and add ", "核对 .gitignore 并加入 ") + "/" + p})
		}
	}
}
