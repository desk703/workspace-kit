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

	"github.com/desk703/workspace-kit/internal/workspace"
)

const version = workspace.Version
const usage = `Workspace Kit · wk COMMAND [--root DIR] [--json]
  prime | inspect | init | version
  workflow [task|skill|review]
  task list [--parent ID] [--kind KIND] [--status STATE] [--query TEXT]
  task new ID [--kind KIND] | task show [ID] | task prime [ID] [--handoff]
  task update [ID] [--status STATE] [--next TEXT] [--kind KIND] [--owner NAME] [--if-match REV] [--dry-run] [--add-fields]
  skill list | skill new NAME | skill show NAME | skill check
  repo list | repo path NAME | repo status [NAME]
  check run ID    Execute one trusted check (no --json)

Without --root, find the nearest workspace-kit.json up to the Git boundary.
Use ID or PARENT/CHILD for tasks. Omit a task ID only inside its directory. Use wk workflow for guidance.
`

type options struct {
	command, id, root, status, query, parent, kind string
	json, handoff                                  bool
	change                                         workspace.Change
}

func run(args []string, out, errOut io.Writer) int {
	if len(args) == 0 || args[0] == "help" || args[0] == "-h" || args[0] == "--help" {
		fmt.Fprint(out, usage)
		return 0
	}
	o := options{command: args[0]}
	args = args[1:]
	switch o.command {
	case "task", "check", "repo", "skill":
		if len(args) > 0 {
			o.command += " " + args[0]
			args = args[1:]
		}
	}
	invalid := func() int { fmt.Fprint(errOut, usage); return 2 }
	switch o.command {
	case "task new", "skill new", "skill show", "repo path", "check run":
		if len(args) == 0 || strings.HasPrefix(args[0], "-") {
			return invalid()
		}
		o.id, args = args[0], args[1:]
		if o.id == "" {
			return invalid()
		}
	case "task show", "task prime", "task update", "repo status", "workflow":
		if len(args) > 0 && !strings.HasPrefix(args[0], "-") {
			o.id, args = args[0], args[1:]
			if o.id == "" {
				return invalid()
			}
		}
	case "version", "init", "prime", "inspect", "task list", "repo list", "skill list", "skill check":
	default:
		return invalid()
	}
	flags := flag.NewFlagSet("wk", flag.ContinueOnError)
	flags.SetOutput(errOut)
	flags.StringVar(&o.root, "root", "", "explicit workspace directory")
	flags.BoolVar(&o.json, "json", false, "one JSON object")
	switch o.command {
	case "task new":
		flags.Func("kind", "task kind", func(v string) error { o.change.Kind = &v; return nil })
	case "task list":
		flags.Func("parent", "list direct children", func(v string) error {
			if v == "" {
				return errors.New("missing parent ID")
			}
			o.parent = v
			return nil
		})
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
		flags.Func("if-match", "expected card revision", func(v string) error {
			if v == "" {
				return errors.New("missing revision")
			}
			o.change.IfMatch = v
			return nil
		})
		flags.BoolVar(&o.change.DryRun, "dry-run", false, "preview entire proposed card")
		flags.BoolVar(&o.change.AddFields, "add-fields", false, "explicitly add missing header fields")
	}
	if err := flags.Parse(args); err != nil {
		if err == flag.ErrHelp {
			return 0
		}
		return 2
	}
	explicit := false
	flags.Visit(func(f *flag.Flag) {
		if f.Name == "root" {
			explicit = true
		}
	})
	if flags.NArg() != 0 || explicit && o.root == "" || o.command == "check run" && o.json {
		return invalid()
	}
	if err := o.execute(out, errOut); err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) && exit.ExitCode() > 0 {
			return exit.ExitCode()
		}
		fmt.Fprintln(errOut, "wk:", err)
		return 1
	}
	return 0
}

func (o options) execute(out, errOut io.Writer) error {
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
		return emit(map[string]any{"schemaVersion": 1, "path": "workspace-kit.json"}, "Created workspace-kit.json\n")
	}
	explicitRoot := o.root != ""
	if !explicitRoot {
		root, err := workspace.Discover(".")
		if err != nil {
			return err
		}
		o.root = root
	} else if o.id == "" && (o.command == "task prime" || o.command == "task show" || o.command == "task update") {
		return errors.New("specify a task ID with an explicit --root")
	}
	w, err := workspace.Open(o.root)
	if err != nil {
		return err
	}
	defer w.Close()
	id := o.id
	switch o.command {
	case "check run":
		return w.RunCheck(id, out, errOut)
	case "workflow":
		body, err := workspace.Workflow(id)
		if err != nil {
			return err
		}
		var b strings.Builder
		fmt.Fprintf(&b, "wk %s · %s\n%s\n", version, w.Root(), body)
		if w.Guide != "" {
			fmt.Fprintf(&b, "本仓指南 %s\n", w.Guide)
		}
		for _, s := range w.Routes() {
			fmt.Fprintf(&b, "Skill 入口 %s\n", s)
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
		text := fmt.Sprintf("wk %s · %s · %s\n", version, w.Root(), data.Config) + formatInventory(inv)
		for _, route := range data.Routes {
			text += "Skill guide  " + route + "\n"
		}
		return emit(data, text)
	case "task new":
		task, err := w.NewTaskWithKind(id, o.change.Kind)
		if err != nil {
			return err
		}
		local := strings.TrimSuffix(task.Path, "TASK.md") + "local"
		return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "task": task, "local": local}, fmt.Sprintf("Created %s/%s\nMaterials %s\n", w.Root(), task.Path, local))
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
		return emit(d, formatDetail(d))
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
			text = fmt.Sprintf("Created %s/%s\n", w.Root(), s.Path)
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
			fmt.Fprintf(&b, "Guide  %s\n", route)
		}
		for _, s := range skills {
			if s.Problem != "" {
				issues++
				fmt.Fprintf(&b, "%s  %s\n", s.Path, s.Problem)
			} else if o.command == "skill list" {
				fmt.Fprintf(&b, "%s  %s  %s\n", s.Name, s.Path, s.Description)
			}
		}
		fmt.Fprintf(&b, "%d skills · %d issues\n", len(skills), issues)
		if err := emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "routes": w.Routes(), "skills": skills, "issues": issues}, b.String()); err != nil {
			return err
		}
		if o.command == "skill check" && issues > 0 {
			return errors.New("invalid Skill metadata")
		}
		return nil
	case "repo list", "repo status", "repo path":
		repos, err := w.Repos(id, o.command == "repo status")
		if err != nil {
			return err
		}
		var b strings.Builder
		if o.command == "repo status" {
			fmt.Fprintln(&b, "Local refs only · no fetch")
		}
		for _, r := range repos {
			if o.command == "repo path" {
				return emit(map[string]any{"schemaVersion": 1, "root": w.Root(), "path": r.Path, "repository": r}, r.Path+"\n")
			}
			fmt.Fprintf(&b, "%s  %s → %s", r.Name, r.Declared, r.Path)
			if r.State != "" {
				fmt.Fprintf(&b, "  %s %s %s %s %s %s", r.State, r.Branch, r.Commit, r.Upstream, r.Difference, r.Warning)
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
			startup = workspace.Startup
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
		text := fmt.Sprintf("wk %s · %s\n", version, w.Root()) + formatReport(report, o.command == "prime")
		if startup != "" {
			text += formatContext(*context) + startup + "\n"
		}
		return emit(data, text)
	}
}

func formatDetail(d workspace.Detail) string {
	var b strings.Builder
	fmt.Fprintf(&b, "# %s [%s] · %s\n\nRoot  %s\nTask  %s\nLocal  %s\nRevision  %s\n", d.Task.ID, d.Task.Status, d.Task.Title, d.Root, d.Task.Path, d.Local, d.Revision)
	if d.Entries != nil {
		formatEntries(&b, *d.Entries)
	}
	if d.ParentPath != "" {
		fmt.Fprintln(&b, "Parent ", d.Task.ParentID, d.ParentPath)
	}
	if d.Resume != "" {
		fmt.Fprintln(&b, "Resume ", d.Resume)
	}
	if d.Header != "" {
		fmt.Fprintf(&b, "\n%s\n", d.Header)
	} else if d.Task.Next != "" {
		fmt.Fprintln(&b, "下一步", d.Task.Next)
	}
	if d.Current != "" {
		fmt.Fprintf(&b, "\n## 本轮工作\n%s\n", d.Current)
	}
	if len(d.Sections) > 0 {
		fmt.Fprintln(&b, "\n原卡章节", strings.Join(d.Sections, " · "))
	}
	if len(d.Related) > 0 {
		fmt.Fprintln(&b, "关联任务", strings.Join(d.Related, " · "))
	}
	for _, v := range d.Warnings {
		fmt.Fprintln(&b, "Warning:", v)
	}
	if len(d.Handoff) > 0 {
		fmt.Fprintln(&b, "\n## 交接核对")
		for _, v := range d.Handoff {
			fmt.Fprintln(&b, "- "+v)
		}
	}
	return b.String()
}

func formatInventory(inv workspace.Inventory) string {
	var text strings.Builder
	fmt.Fprintf(&text, "%s  ·  %q\n", inv.Workspace, inv.TasksDir)
	if inv.Workflow != "" {
		fmt.Fprintf(&text, "Workflow  %q\n", inv.Workflow)
	}
	if inv.Guide != "" {
		fmt.Fprintf(&text, "Guide  %q\n", inv.Guide)
	}
	if inv.TaskTemplate != "" {
		fmt.Fprintf(&text, "Template  %q\n", inv.TaskTemplate)
	}
	if inv.RepositoryManifest != "" {
		fmt.Fprintf(&text, "Manifest  %q\n", inv.RepositoryManifest)
	}
	if len(inv.Exclude) > 0 {
		fmt.Fprintf(&text, "Exclude  %q\n", inv.Exclude)
	}
	for _, name := range slices.Sorted(maps.Keys(inv.Repositories)) {
		fmt.Fprintf(&text, "Repo  %q  %q\n", name, inv.Repositories[name])
	}
	for _, name := range inv.Skills {
		fmt.Fprintf(&text, "Skill  %q\n", name)
	}
	for _, id := range slices.Sorted(maps.Keys(inv.Checks)) {
		c := inv.Checks[id]
		fmt.Fprintf(&text, "Check  %s  %q  %q\n", id, c.Description, c.Command)
	}
	return text.String()
}

func formatReport(report workspace.Report, prime bool) string {
	var text strings.Builder
	fmt.Fprintf(&text, "%s  ·  %q\n", report.Workspace, report.TasksDir)
	if !prime && report.Guide != "" {
		fmt.Fprintf(&text, "Guide  %q\n", report.Guide)
	}
	if report.ParentID != "" {
		fmt.Fprintln(&text, "Parent ", report.ParentID)
	}
	var counts []string
	for _, state := range workspace.States {
		counts = append(counts, fmt.Sprintf("%s %d", state, report.Counts[state]))
	}
	fmt.Fprintln(&text, strings.Join(counts, " · "))
	for _, warning := range report.Warnings {
		fmt.Fprintln(&text, "Warning:", warning)
	}
	if report.Counts["unknown"] > 0 && prime {
		fmt.Fprintln(&text, "Review unknown cards with wk task list.")
	}
	for _, task := range report.Tasks {
		fmt.Fprintf(&text, "[%s] %q  %s", task.Status, task.Path, task.Title)
		if task.ParentID != "" {
			fmt.Fprintf(&text, "  ID %q", task.ID)
		}
		formatMetadata(&text, task)
		if task.Next != "" {
			fmt.Fprintf(&text, "  → %s", task.Next)
		}
		fmt.Fprintln(&text)
	}
	return text.String()
}

func formatEntries(b *strings.Builder, e workspace.Entries) {
	fmt.Fprintln(b, "Config ", e.Config)
	if e.Workflow != "" {
		fmt.Fprintln(b, "Workflow ", e.Workflow)
	}
	if e.Guide != "" {
		fmt.Fprintln(b, "Guide ", e.Guide)
	}
	for _, rule := range e.Rules {
		fmt.Fprintln(b, "Rules ", rule)
	}
	for _, route := range e.Routes {
		fmt.Fprintln(b, "Skill guide ", route)
	}
}

func formatContext(c workspace.Context) string {
	var b strings.Builder
	fmt.Fprintln(&b, "Context ", c.State)
	if c.Reason != "" {
		fmt.Fprintln(&b, "Warning:", c.Reason)
	}
	if t := c.Task; t != nil {
		fmt.Fprintf(&b, "Current  %q [%s] %s\nTask  %s\nLocal  %s\nRevision  %s\n", t.ID, t.Status, t.Title, t.Path, c.Local, c.Revision)
		if t.Kind != "" || t.Owner != "" {
			formatMetadata(&b, *t)
			fmt.Fprintln(&b)
		}
		if t.Next != "" {
			fmt.Fprintln(&b, "Next ", t.Next)
		}
		if c.ParentPath != "" {
			fmt.Fprintln(&b, "Parent ", t.ParentID, c.ParentPath)
		}
		if c.Resume != "" {
			fmt.Fprintln(&b, "Resume ", c.Resume)
		}
	}
	formatEntries(&b, c.Entries)
	return b.String()
}

func formatMetadata(b *strings.Builder, t workspace.Task) {
	if t.Kind != "" {
		fmt.Fprintf(b, "  Kind %q", t.Kind)
	}
	if t.Owner != "" {
		fmt.Fprintf(b, "  Owner %q", t.Owner)
	}
}

func main() { os.Exit(run(os.Args[1:], os.Stdout, os.Stderr)) }
