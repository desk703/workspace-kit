// Command wk manages a local Workspace Kit directory.
package main

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"maps"
	"os"
	"os/exec"
	"slices"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
	"github.com/desk703/workspace-kit/internal/workspace"
)

const version = workspace.Version

type options struct {
	lang                                           i18n.Language
	command, id, root, status, query, parent, kind string
	json, handoff                                  bool
	change                                         workspace.Change
}

// Parse the leading flags and the command's flags separately so literal
// option names in --next, --owner, and other values stay intact.
func commonFlags(requested *string, help *bool) *flag.FlagSet {
	flags := flag.NewFlagSet("wk", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	flags.Usage = func() {}
	flags.BoolVar(help, "help", false, "show help")
	flags.BoolVar(help, "h", false, "show help")
	flags.Func("lang", "interface language (auto, en, zh)", func(value string) error {
		name, ok := languageName(value)
		if !ok {
			return errors.New("expected auto, en or zh")
		}
		*requested = name
		return nil
	})
	return flags
}

func run(args []string, out, errOut io.Writer) int {
	requested := strings.TrimSpace(os.Getenv("WK_LANG"))
	if requested == "" {
		requested = "auto"
	}
	var help bool
	leading := commonFlags(&requested, &help)
	if err := leading.Parse(args); err != nil {
		fmt.Fprintln(errOut, "wk:", flagError(language(requested), err))
		return 2
	}
	args = leading.Args()
	if help || len(args) == 0 {
		fmt.Fprint(out, usage(language(requested)))
		return 0
	}
	o := options{command: args[0]}
	args = args[1:]
	switch o.command {
	case "task", "check", "repo", "skill":
		if len(args) > 0 && !strings.HasPrefix(args[0], "-") {
			o.command += " " + args[0]
			args = args[1:]
		}
	}
	var required, unknown, emptyID bool
	switch o.command {
	case "task new", "skill new", "skill show", "repo path", "check run":
		required = true
		fallthrough
	case "task show", "task prime", "task update", "repo status", "workflow":
		if len(args) > 0 && !strings.HasPrefix(args[0], "-") {
			o.id, args = args[0], args[1:]
			emptyID = o.id == ""
		}
	case "version", "init", "prime", "inspect", "task list", "repo list", "skill list", "skill check":
	default:
		unknown = true
	}
	flags := commonFlags(&requested, &help)
	flags.StringVar(&o.root, "root", "", "explicit workspace directory")
	flags.BoolVar(&o.json, "json", false, "one JSON object")
	switch o.command {
	case "task new":
		flags.Func("kind", "task kind", func(v string) error { o.change.Kind = &v; return nil })
	case "task list":
		flags.StringVar(&o.parent, "parent", "", "list direct children")
		flags.StringVar(&o.kind, "kind", "", "match exact kind")
		flags.StringVar(&o.status, "status", "", "filter state")
		flags.StringVar(&o.query, "query", "", "match ID or title")
	case "task prime":
		flags.BoolVar(&o.handoff, "handoff", false, "include handoff checklist")
	case "task update":
		flags.Func("kind", "task kind", func(v string) error { o.change.Kind = &v; return nil })
		flags.Func("owner", "task owner", func(v string) error { o.change.Owner = &v; return nil })
		flags.Func("status", "planned, active, blocked, review or done", func(v string) error { o.change.Status = &v; return nil })
		flags.Func("next", "next action (empty clears it)", func(v string) error { o.change.Next = &v; return nil })
		flags.StringVar(&o.change.IfMatch, "if-match", "", "expected card revision")
		flags.BoolVar(&o.change.DryRun, "dry-run", false, "preview entire proposed card")
		flags.BoolVar(&o.change.AddFields, "add-fields", false, "explicitly add missing header fields")
	}
	err := flags.Parse(args)
	o.lang = language(requested)
	if err != nil {
		fmt.Fprintln(errOut, "wk:", flagError(o.lang, err))
		return 2
	}
	if o.command == "help" {
		fmt.Fprint(out, usage(o.lang))
		return 0
	}
	if help {
		printHelp(out, flags, o.lang)
		return 0
	}
	invalid := func(en, zh string, value string) int {
		fmt.Fprintf(errOut, "wk: "+o.lang.Text(en, zh)+"\n", value)
		return 2
	}
	var emptyFlag string
	flags.Visit(func(f *flag.Flag) {
		if (f.Name == "root" || f.Name == "parent" || f.Name == "if-match") && f.Value.String() == "" {
			emptyFlag = f.Name
		}
	})
	switch {
	case unknown:
		fmt.Fprint(errOut, usage(o.lang))
		return 2
	case emptyID || (required && o.id == ""):
		return invalid("%s requires an ID or name", "%s 需要指定 ID 或名称", o.command)
	case emptyFlag != "":
		return invalid("--%s cannot be empty", "--%s 不能为空", emptyFlag)
	case flags.NArg() != 0:
		return invalid("unexpected argument %q", "多余的参数 %q", flags.Arg(0))
	case o.command == "check run" && o.json:
		return invalid("%s does not support --json", "%s 不支持 --json", o.command)
	}
	if err := o.execute(out, errOut); err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) && exit.ExitCode() > 0 {
			return exit.ExitCode()
		}
		fmt.Fprintln(errOut, "wk:", o.lang.Error(err))
		return 1
	}
	return 0
}

func (o options) execute(out, errOut io.Writer) error {
	tr := o.lang.Text
	emit := func(data any, text string) error {
		if o.json {
			return json.NewEncoder(out).Encode(data)
		}
		_, err := io.WriteString(out, text)
		return err
	}
	if o.command == "version" {
		return emit(map[string]any{"schemaVersion": 1, "version": version}, "wk "+version+"\n")
	}
	if o.command == "init" {
		if o.root == "" {
			o.root = "."
		}
		if err := workspace.Init(o.root); err != nil {
			return err
		}
		return emit(map[string]any{"schemaVersion": 1, "path": "workspace-kit.json"}, tr("Created workspace-kit.json\n", "已创建 workspace-kit.json\n"))
	}
	explicitRoot := o.root != ""
	if !explicitRoot {
		root, err := workspace.Discover(".")
		if err != nil {
			return err
		}
		o.root = root
	} else if o.id == "" && (o.command == "task prime" || o.command == "task show" || o.command == "task update") {
		return i18n.Errorf("specify a task ID with an explicit --root", "使用 --root 时请同时指定任务 ID")
	}
	w, err := workspace.Open(o.root)
	if err != nil {
		return err
	}
	defer w.Close()
	// JSON always uses the same built-in strings, even for nested warnings.
	if !o.json {
		w.Language = o.lang
	}
	id := o.id
	switch o.command {
	case "check run":
		return w.RunCheck(id, out, errOut)
	case "workflow":
		body, err := w.Instructions(id)
		if err != nil {
			return err
		}
		var b strings.Builder
		fmt.Fprintf(&b, "wk %s · %s\n%s\n", version, w.Root(), body)
		if w.Guide != "" {
			fmt.Fprintf(&b, tr("Project guide  %s\n", "本仓指南  %s\n"), w.Guide)
		}
		for _, s := range w.Routes() {
			fmt.Fprintf(&b, tr("Skill guide  %s\n", "技能指南  %s\n"), s)
		}
		return emit(map[string]any{"schemaVersion": 1, "version": version, "root": w.Root(), "topic": id, "instructions": body, "guide": w.Guide, "routes": w.Routes(), "workflow": w.Workflow}, b.String())
	case "inspect":
		inv, err := w.Inspect()
		if err != nil {
			return err
		}
		data := struct {
			workspace.Inventory
			Root      string   `json:"root"`
			Version   string   `json:"version"`
			Config    string   `json:"config"`
			Routes    []string `json:"routes"`
			SkillsDir string   `json:"skillsDir"`
		}{inv, w.Root(), version, w.ConfigSource(), w.Routes(), w.SkillsDir}
		text := fmt.Sprintf("wk %s · %s · %s\n", version, w.Root(), o.label(data.Config)) + o.formatInventory(inv)
		for _, route := range data.Routes {
			text += tr("Skill guide  ", "技能指南  ") + route + "\n"
		}
		return emit(data, text)
	case "task new":
		task, err := w.NewTaskWithKind(id, o.change.Kind)
		if err != nil {
			return err
		}
		local := strings.TrimSuffix(task.Path, "TASK.md") + "local"
		return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "task": task, "local": local}, fmt.Sprintf(tr("Created %s/%s\nMaterials %s\n", "已创建 %s/%s\n材料目录 %s\n"), w.Root(), task.Path, local))
	case "task show", "task prime", "task update":
		if id == "" {
			id, err = w.TaskID(".")
			if err != nil {
				return err
			}
		}
		var d workspace.Detail
		if o.command == "task update" {
			d, err = w.Update(id, o.change)
		} else {
			d, err = w.Detail(id, o.command == "task show", o.handoff)
		}
		if err != nil {
			return err
		}
		if o.command == "task show" || o.change.DryRun {
			return emit(d, d.Body)
		}
		return emit(d, o.formatDetail(d))
	case "skill new", "skill show":
		var s workspace.Skill
		if o.command == "skill new" {
			s, err = w.NewSkill(id)
		} else {
			s, err = w.Skill(id, true)
		}
		if err != nil {
			return err
		}
		text := s.Body
		if o.command == "skill new" {
			text = fmt.Sprintf(tr("Created %s/%s\n", "已创建 %s/%s\n"), w.Root(), s.Path)
		}
		return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "skill": s}, text)
	case "skill list", "skill check":
		skills, err := w.Skills()
		if err != nil {
			return err
		}
		var b strings.Builder
		issues := 0
		for _, route := range w.Routes() {
			fmt.Fprintf(&b, tr("Guide  %s\n", "指南  %s\n"), route)
		}
		for _, s := range skills {
			if s.Problem != "" {
				issues++
				fmt.Fprintf(&b, "%s  %s\n", s.Path, s.Problem)
			} else if o.command == "skill list" {
				fmt.Fprintf(&b, "%s  %s  %s\n", s.Name, s.Path, s.Description)
			}
		}
		fmt.Fprintf(&b, tr("%d skills · %d issues\n", "技能 %d 项 · 问题 %d 个\n"), len(skills), issues)
		if err := emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "routes": w.Routes(), "skills": skills, "issues": issues}, b.String()); err != nil {
			return err
		}
		if o.command == "skill check" && issues > 0 {
			return i18n.Errorf("invalid Skill metadata", "技能元数据无效")
		}
		return nil
	case "repo list", "repo status", "repo path":
		repos, err := w.Repos(id, o.command == "repo status")
		if err != nil {
			return err
		}
		var b strings.Builder
		if o.command == "repo status" {
			fmt.Fprintln(&b, tr("Local refs only · no fetch", "仅查看本地引用，未拉取远端更新"))
		}
		for _, r := range repos {
			if o.command == "repo path" {
				return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "path": r.Path, "repository": r}, r.Path+"\n")
			}
			fmt.Fprintf(&b, "%s  %s → %s", r.Name, r.Declared, r.Path)
			if r.State != "" {
				fmt.Fprintf(&b, "  %s %s %s %s %s %s", o.label(r.State), r.Branch, r.Commit, r.Upstream, r.Difference, r.Warning)
			}
			fmt.Fprintln(&b)
		}
		return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "repositories": repos}, b.String())
	default:
		var report workspace.Report
		if o.parent != "" {
			report, err = w.Children(o.parent)
		} else {
			report, err = w.Tasks()
		}
		if err != nil {
			return err
		}
		var context *workspace.Context
		startup := ""
		if o.command == "prime" {
			report = report.Prime()
			startup = w.Startup()
			dir := "."
			if explicitRoot {
				dir = w.Root()
			}
			current := w.Context(dir)
			context = &current
		} else {
			report, err = report.Filter(o.status, o.query, o.kind)
			if err != nil {
				return err
			}
		}
		data := struct {
			workspace.Report
			Root    string             `json:"root"`
			Version string             `json:"version"`
			Startup string             `json:"startup,omitempty"`
			Context *workspace.Context `json:"context,omitempty"`
		}{report, w.Root(), version, startup, context}
		text := fmt.Sprintf("wk %s · %s\n", version, w.Root()) + o.formatReport(report, o.command == "prime")
		if startup != "" {
			text += o.formatContext(*context) + startup + "\n"
		}
		return emit(data, text)
	}
}

func (o options) formatDetail(d workspace.Detail) string {
	tr := o.lang.Text
	var b strings.Builder
	fmt.Fprintf(&b, tr("# %s [%s] · %s\n\nRoot  %s\nTask  %s\nLocal  %s\nRevision  %s\n", "# %s [%s] · %s\n\n工作区  %s\n任务卡  %s\n本地材料  %s\n版本  %s\n"), d.Task.ID, o.label(d.Task.Status), d.Task.Title, d.Root, d.Task.Path, d.Local, d.Revision)
	if d.Entries != nil {
		o.formatEntries(&b, *d.Entries)
	}
	if d.ParentPath != "" {
		fmt.Fprintln(&b, tr("Parent ", "父任务 "), d.Task.ParentID, d.ParentPath)
	}
	if d.Resume != "" {
		fmt.Fprintln(&b, tr("Resume ", "继续 "), d.Resume)
	}
	if d.Header != "" {
		fmt.Fprintf(&b, "\n%s\n", d.Header)
	} else if d.Task.Next != "" {
		fmt.Fprintln(&b, tr("Next", "下一步"), d.Task.Next)
	}
	if d.Current != "" {
		fmt.Fprintf(&b, tr("\n## Current work\n%s\n", "\n## 本轮工作\n%s\n"), d.Current)
	}
	if len(d.Sections) > 0 {
		fmt.Fprintln(&b, tr("\nCard sections", "\n原卡章节"), strings.Join(d.Sections, " · "))
	}
	if len(d.Related) > 0 {
		fmt.Fprintln(&b, tr("Related tasks", "关联任务"), strings.Join(d.Related, " · "))
	}
	for _, v := range d.Warnings {
		fmt.Fprintln(&b, tr("Warning:", "提醒："), v)
	}
	if len(d.Handoff) > 0 {
		fmt.Fprintln(&b, tr("\n## Handoff checklist", "\n## 交接核对"))
		for _, v := range d.Handoff {
			fmt.Fprintln(&b, "- "+v)
		}
	}
	return b.String()
}

func (o options) formatInventory(inv workspace.Inventory) string {
	tr := o.lang.Text
	var text strings.Builder
	fmt.Fprintf(&text, "%s  ·  %q\n", inv.Workspace, inv.TasksDir)
	if inv.Workflow != "" {
		fmt.Fprintf(&text, tr("Workflow  %q\n", "工作流  %q\n"), inv.Workflow)
	}
	if inv.Guide != "" {
		fmt.Fprintf(&text, tr("Guide  %q\n", "指南  %q\n"), inv.Guide)
	}
	if inv.TaskTemplate != "" {
		fmt.Fprintf(&text, tr("Template  %q\n", "模板  %q\n"), inv.TaskTemplate)
	}
	if inv.RepositoryManifest != "" {
		fmt.Fprintf(&text, tr("Manifest  %q\n", "仓库清单  %q\n"), inv.RepositoryManifest)
	}
	if len(inv.Exclude) > 0 {
		fmt.Fprintf(&text, tr("Exclude  %q\n", "排除  %q\n"), inv.Exclude)
	}
	for _, name := range slices.Sorted(maps.Keys(inv.Repositories)) {
		fmt.Fprintf(&text, tr("Repo  %q  %q\n", "仓库  %q  %q\n"), name, inv.Repositories[name])
	}
	for _, name := range inv.Skills {
		fmt.Fprintf(&text, tr("Skill  %q\n", "技能  %q\n"), name)
	}
	for _, id := range slices.Sorted(maps.Keys(inv.Checks)) {
		c := inv.Checks[id]
		fmt.Fprintf(&text, tr("Check  %s  %q  %q\n", "检查  %s  %q  %q\n"), id, c.Description, c.Command)
	}
	return text.String()
}

func (o options) formatReport(report workspace.Report, prime bool) string {
	tr := o.lang.Text
	var text strings.Builder
	fmt.Fprintf(&text, "%s  ·  %q\n", report.Workspace, report.TasksDir)
	if !prime && report.Guide != "" {
		fmt.Fprintf(&text, tr("Guide  %q\n", "指南  %q\n"), report.Guide)
	}
	if report.ParentID != "" {
		fmt.Fprintln(&text, tr("Parent ", "父任务 "), report.ParentID)
	}
	var counts []string
	for _, state := range workspace.States {
		counts = append(counts, fmt.Sprintf("%s %d", o.label(state), report.Counts[state]))
	}
	fmt.Fprintln(&text, strings.Join(counts, " · "))
	for _, warning := range report.Warnings {
		fmt.Fprintln(&text, tr("Warning:", "提醒："), warning)
	}
	if report.Counts["unknown"] > 0 && prime {
		fmt.Fprintln(&text, tr("Review unknown cards with wk task list.", "请用 wk task list 核对状态未知的任务卡。"))
	}
	for _, task := range report.Tasks {
		fmt.Fprintf(&text, "[%s] %q  %s", o.label(task.Status), task.Path, task.Title)
		if task.ParentID != "" {
			fmt.Fprintf(&text, "  ID %q", task.ID)
		}
		o.formatMetadata(&text, task)
		if task.Next != "" {
			fmt.Fprintf(&text, "  → %s", task.Next)
		}
		fmt.Fprintln(&text)
	}
	return text.String()
}

func (o options) formatEntries(b *strings.Builder, e workspace.Entries) {
	tr := o.lang.Text
	fmt.Fprintln(b, tr("Config ", "配置 "), o.label(e.Config))
	if e.Workflow != "" {
		fmt.Fprintln(b, tr("Workflow ", "工作流 "), e.Workflow)
	}
	if e.Guide != "" {
		fmt.Fprintln(b, tr("Guide ", "指南 "), e.Guide)
	}
	for _, rule := range e.Rules {
		fmt.Fprintln(b, tr("Rules ", "规则 "), rule)
	}
	for _, route := range e.Routes {
		fmt.Fprintln(b, tr("Skill guide ", "技能指南 "), route)
	}
}

func (o options) formatContext(c workspace.Context) string {
	tr := o.lang.Text
	var b strings.Builder
	fmt.Fprintln(&b, tr("Context ", "当前任务 "), o.label(c.State))
	if c.Reason != "" {
		fmt.Fprintln(&b, tr("Warning:", "提醒："), c.Reason)
	}
	if t := c.Task; t != nil {
		fmt.Fprintf(&b, tr("Current  %q [%s] %s\nTask  %s\nLocal  %s\nRevision  %s\n", "当前  %q [%s] %s\n任务卡  %s\n本地材料  %s\n版本  %s\n"), t.ID, o.label(t.Status), t.Title, t.Path, c.Local, c.Revision)
		if t.Kind != "" || t.Owner != "" {
			o.formatMetadata(&b, *t)
			fmt.Fprintln(&b)
		}
		if t.Next != "" {
			fmt.Fprintln(&b, tr("Next ", "下一步 "), t.Next)
		}
		if c.ParentPath != "" {
			fmt.Fprintln(&b, tr("Parent ", "父任务 "), t.ParentID, c.ParentPath)
		}
		if c.Resume != "" {
			fmt.Fprintln(&b, tr("Resume ", "继续 "), c.Resume)
		}
	}
	o.formatEntries(&b, c.Entries)
	return b.String()
}

func (o options) formatMetadata(b *strings.Builder, t workspace.Task) {
	tr := o.lang.Text
	if t.Kind != "" {
		fmt.Fprintf(b, tr("  Kind %q", "  类型 %q"), t.Kind)
	}
	if t.Owner != "" {
		fmt.Fprintf(b, tr("  Owner %q", "  负责人 %q"), t.Owner)
	}
}

func main() { os.Exit(run(os.Args[1:], os.Stdout, os.Stderr)) }
