package workspace

import (
	"crypto/sha256"
	"fmt"
	"io"
	"path"
	"regexp"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/desk703/workspace-kit/internal/i18n"
)

type Summary struct {
	Goal          string `json:"goal"`
	Authorization string `json:"authorization"`
	Current       string `json:"current"`
}
type Detail struct {
	*Summary
	SchemaVersion int    `json:"schemaVersion"`
	Root          string `json:"root"`
	Task          Task   `json:"task"`

	Revision string `json:"revision"`
	Header   string `json:"header,omitempty"`

	Sections []string `json:"sections,omitempty"`
	Related  []string `json:"related,omitempty"`

	Handoff  []string `json:"handoff,omitempty"`
	Warnings []string `json:"warnings,omitempty"`
	Body     string   `json:"body,omitempty"`
}

// Check every ancestor and reject linked cards.
func (w *Workspace) checkFile(name string) error {
	if w.excluded(name) {
		return errExcluded
	}
	if err := w.directory(path.Dir(name), false); err != nil {
		return err
	}
	info, err := w.root.Lstat(name)
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() {
		return i18n.Errorf("%s: expected a regular file", "%s：需要普通文件", name)
	}
	return nil
}

func (w *Workspace) document(name string) (string, error) {
	if err := w.checkFile(name); err != nil {
		return "", err
	}
	f, err := w.root.Open(name)
	if err != nil {
		return "", err
	}
	defer f.Close()
	const limit = 16 << 20
	data, err := io.ReadAll(io.LimitReader(f, limit+1))
	if err != nil {
		return "", err
	}
	if len(data) > limit || !utf8.Valid(data) {
		return "", i18n.Errorf("%s: expected UTF-8 within 16 MiB", "%s：文件需使用 UTF-8 编码且不超过 16 MiB", name)
	}
	return string(data), nil
}

func revision(body string) string { return fmt.Sprintf("%x", sha256.Sum256([]byte(body))) }

var taskLink = regexp.MustCompile(`\]\(([^)\n]*TASK\.md(?:#[^)\n]*)?)\)`)

func (w *Workspace) Detail(id string, full, handoff bool) (Detail, error) {
	return w.ReadDetail(id, full, handoff, false)
}
func (w *Workspace) ReadDetail(id string, full, handoff, archive bool) (Detail, error) {
	var d Detail
	t, body, err := w.card(id, archive)
	if err != nil {
		return d, err
	}
	d.SchemaVersion, d.Root, d.Task, d.Revision = 2, w.Root(), t, revision(body)
	if full {
		d.Body = body
		return d, nil
	}
	d.context(body, w.Language)
	if handoff {
		d.Handoff = []string{
			w.Language.Text("Check the inputs, versions, and excluded alternatives. Keep the agreed scope and reconfirm permissions.", "核对起始输入、版本及排除的候选。保留已确认范围，重新核实操作授权。"),
			w.Language.Text("Share the original feedback, reproduction steps, candidates, and evidence. Provide a separate link for materials in local/ when switching machines.", "交接原反馈、复现条件、候选与证据。local/ 仅为本机路径，跨机需另给取件引用。"),
			w.Language.Text("Record testing, approval, receipt, integration, and release separately. List what remains unverified, who takes over, and the next step.", "分别确认实测、人工认可、接收、集成与发布。列出未验证项、接收人和下一步。")}
		if d.Current == "" {
			d.Warnings = append(d.Warnings, w.Language.Text("No Current work section. Check the baseline, evidence, decisions, and retests before handing off.", "缺少本轮工作段，交接前核对基线、证据、决定与复测项。"))
		}
		if t.Next == "" && t.Status != "done" {
			d.Warnings = append(d.Warnings, w.Language.Text("No next step confirmed. Check the original card.", "未确认下一步，请核对原卡。"))
		}
	}
	return d, nil
}

func standaloneHint(line string) bool {
	rest, ok := strings.CutPrefix(line, "<!--")
	if !ok {
		return false
	}
	content, tail, closed := strings.Cut(rest, "-->")
	return closed && tail == "" && !strings.Contains(content, "--") && !strings.HasPrefix(content, ">") && !strings.HasPrefix(content, "->")
}

func (d *Detail) context(body string, lang i18n.Language) {
	const limit = 1600
	d.Summary = &Summary{}
	type section struct {
		strings.Builder
		seen, unsafe bool
	}
	var header, goal, auth, current section
	active := &header
	fence := ""
	inComment := false
	for raw := range strings.Lines(body) {
		s := strings.TrimSpace(raw)
		if fence != "" {
			if strings.HasPrefix(s, fence) && strings.Trim(s, fence[:1]) == "" {
				fence = ""
			}
			continue
		}
		// Only one complete, standalone template hint can be dropped.
		// A prefix/suffix check alone swallows visible restrictions between comments.
		if inComment || strings.Contains(s, "<!--") || strings.Contains(s, "-->") {
			if !inComment && standaloneHint(s) {
				continue
			}
			if active != nil {
				active.unsafe = true
			}
			// An ambiguous heading could conceal a second scope section.
			if strings.Contains(s, "##") || inComment && strings.Contains(s, "<!--") {
				auth.unsafe = true
			}
			inComment = strings.LastIndex(s, "<!--") > strings.LastIndex(s, "-->") || inComment && !strings.Contains(s, "-->")
			continue
		}
		if strings.HasPrefix(s, "```") || strings.HasPrefix(s, "~~~") {
			fence = s[:len(s)-len(strings.TrimLeft(s, s[:1]))]
			if active != nil {
				active.unsafe = true
			}
			if active == &header {
				active = nil
			}
			continue
		}
		if active == &auth && strings.HasPrefix(s, ">") {
			auth.unsafe = true
		}
		if strings.HasPrefix(s, "## ") || strings.HasPrefix(s, "##\t") {
			title := strings.TrimSpace(s[3:])
			// Markdown permits trailing closing marks after a space.
			if prefix := strings.TrimRight(title, "#"); strings.HasSuffix(prefix, " ") || strings.HasSuffix(prefix, "\t") {
				title = strings.TrimSpace(prefix)
			}
			if len(d.Sections) < 12 {
				d.Sections = append(d.Sections, brief(title))
			}
			switch strings.ToLower(title) {
			case "目标", "goal":
				active = &goal
			case "范围与授权", "scope and authorization":
				active = &auth
			case "本轮工作", "current work":
				active = &current
			default:
				active = nil
			}
			if active != nil {
				if active.seen {
					active.unsafe = true
				}
				active.seen = true
			}
			continue
		}
		if active != nil {
			if active.Len()+len(raw) > 12000 {
				active.unsafe = true
			} else {
				active.WriteString(raw)
			}
		}
		// Keep only literal references, even when a project puts them in a separate handoff table.
		if len(d.Related) < 12 {
			for _, m := range taskLink.FindAllStringSubmatch(raw, 12-len(d.Related)) {
				if len(m[1]) <= 512 && !slices.Contains(d.Related, m[1]) {
					d.Related = append(d.Related, m[1])
				}
			}
		}
	}
	if inComment {
		auth.unsafe = true
	}
	clip := func(part *section) string {
		text := strings.TrimSpace(part.String())
		if part.unsafe || utf8.RuneCountInString(text) > limit {
			d.Warnings = append(d.Warnings, lang.Text("Incomplete or ambiguous summary. Read the original card before acting.", "摘要不完整或有歧义，操作前请核对原卡。"))
			return ""
		}
		return text
	}
	d.Header, d.Goal, d.Authorization, d.Current = clip(&header), clip(&goal), clip(&auth), clip(&current)
	if d.Authorization == "" {
		d.Warnings = append(d.Warnings, lang.Text("Authorization unconfirmed. Read TASK.md and confirm scope before acting.", "授权尚未确认，请读取 TASK.md 并在行动前确认范围。"))
	}
}
