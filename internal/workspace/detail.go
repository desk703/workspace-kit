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

func (r Report) Filter(state, query, kind string) (Report, error) {
	if state != "" && !slices.Contains(States, state) {
		return r, i18n.Errorf("unrecognized state %q", "无法识别状态 %q", state)
	}
	query = strings.ToLower(query)
	filtered := []Task{}
	for _, t := range r.Tasks {
		if kind != "" && t.Kind != kind || state != "" && t.Status != state {
			continue
		}
		if strings.Contains(strings.ToLower(t.Title), query) || strings.Contains(strings.ToLower(t.ID), query) {
			filtered = append(filtered, t)
		}
	}
	r.Tasks = filtered
	return r, nil
}

type Detail struct {
	*Entries
	ParentPath    string   `json:"parentPath,omitempty"`
	SchemaVersion int      `json:"schemaVersion"`
	Root          string   `json:"root"`
	Task          Task     `json:"task"`
	Local         string   `json:"local"`
	Revision      string   `json:"revision"`
	Header        string   `json:"header,omitempty"`
	Current       string   `json:"current,omitempty"`
	Sections      []string `json:"sections,omitempty"`
	Related       []string `json:"related,omitempty"`
	Resume        string   `json:"resume,omitempty"`
	Handoff       []string `json:"handoff,omitempty"`
	Warnings      []string `json:"warnings,omitempty"`
	Body          string   `json:"body,omitempty"`
}

// Check every ancestor and reject linked cards.
func (w *Workspace) checkFile(name string) error {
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
	var d Detail
	dir, err := w.taskPath(id)
	if err != nil {
		return d, err
	}
	name := dir + "/TASK.md"
	body, err := w.document(name)
	if err != nil {
		return d, err
	}
	t, err := parse(strings.NewReader(body), w.StatusAliases)
	if err != nil {
		t = Task{Status: "unknown"}
		d.Warnings = append(d.Warnings, w.Language.Error(err))
	}
	t.locate(id, dir)
	d.SchemaVersion, d.Root, d.Task, d.Local, d.Revision = 1, w.Root(), t, dir+"/local", revision(body)
	if t.ParentID != "" {
		d.ParentPath = path.Join(w.taskDir(), t.ParentID, "TASK.md")
	}
	if st, err := w.root.Lstat(dir + "/NEXT.md"); err == nil && st.Mode().IsRegular() {
		d.Resume = dir + "/NEXT.md"
	}
	if full {
		d.Body = body
		return d, nil
	}
	entries := w.entries(dir)
	d.Entries = &entries
	d.context(body, w.Language)
	if t.Status == "unknown" {
		d.Warnings = append(d.Warnings, w.Language.Text("Check the status on the original card. Do not infer progress from its history.", "核对原卡状态，不从历史记录推断进度。"))
	}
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

func (d *Detail) context(body string, lang i18n.Language) {
	var header, current strings.Builder
	inHeader, inCurrent, found := true, false, false
	fence := ""
	for raw := range strings.Lines(body) {
		s := strings.TrimSpace(raw)
		// A one-line template hint does not count as handoff evidence.
		if strings.HasPrefix(s, "<!--") && strings.HasSuffix(s, "-->") {
			continue
		}
		if fence != "" {
			if strings.HasPrefix(s, fence) {
				fence = ""
			}
			continue
		}
		if strings.HasPrefix(s, "```") || strings.HasPrefix(s, "~~~") {
			fence = s[:3]
			inHeader = false
			continue
		}
		if endOfHeader(s) {
			inHeader = false
		}
		if strings.HasPrefix(s, "## ") {
			title := strings.TrimSpace(s[3:])
			if len(d.Sections) < 12 {
				d.Sections = append(d.Sections, brief(title))
			}
			inCurrent = title == "本轮工作" || strings.EqualFold(title, "Current work")
			if inCurrent && found {
				d.Warnings = append(d.Warnings, lang.Text("Multiple Current work sections found. Check the original card.", "存在多个本轮工作段，请核对原卡。"))
				current.Reset()
				inCurrent = false
			}
			found = found || inCurrent
			continue
		}
		if inHeader && header.Len() < 12000 {
			header.WriteString(raw)
		}
		if inCurrent && current.Len() < 12000 {
			current.WriteString(raw)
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
	clip := func(text string) string {
		r := []rune(strings.TrimSpace(text))
		if len(r) > 1600 {
			d.Warnings = append(d.Warnings, lang.Text("Summary truncated. Run wk task show to read the full card.", "摘要截断，请用 wk task show 查看原卡。"))
			return string(r[:1600]) + "…"
		}
		return string(r)
	}
	d.Header, d.Current = clip(header.String()), clip(current.String())
}
