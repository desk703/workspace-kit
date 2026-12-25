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
	"path/filepath"
	"slices"
	"strings"

	"github.com/desk703/workspace-kit/internal/i18n"
	"github.com/desk703/workspace-kit/internal/update"
	"github.com/desk703/workspace-kit/internal/workspace"
)

// Set by the release build. Source builds never upgrade themselves.
var version = "dev"

type options struct {
	lang                               i18n.Language
	command, id, arg, root, name, task string
	checkOnly, major                   bool
	json, handoff, git                 bool
	filter                             workspace.Filter
	change                             workspace.Change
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
		requested = "en"
	}
	var help bool
	var o options
	leading := commonFlags(&requested, &help)
	leading.StringVar(&o.root, "root", "", "workspace root")
	leading.BoolVar(&o.json, "json", false, "return JSON")
	if err := leading.Parse(args); err != nil {
		fmt.Fprintln(errOut, "wk:", flagError(language(requested), err))
		return 2
	}
	if leading.Lookup("root").Value.String() == "" {
		bad := false
		leading.Visit(func(f *flag.Flag) {
			if f.Name == "root" {
				bad = true
			}
		})
		if bad {
			fmt.Fprintln(errOut, "--root cannot be empty")
			return 2
		}
	}
	args = leading.Args()
	if help {
		fmt.Fprint(out, usage(language(requested)))
		return 0
	}
	take := func() string {
		if len(args) == 0 || strings.HasPrefix(args[0], "-") {
			return ""
		}
		v := args[0]
		args = args[1:]
		return v
	}
	o.command = take()
	switch o.command {
	case "workspace", "task", "repo", "check":
		if sub := take(); sub != "" {
			o.command += " " + sub
		}
	}
	var n int
	switch o.command {
	case "workspace link", "repo add":
		n = 2
	case "task new", "repo remove", "workspace unlink", "task archive", "task restore", "repo path", "check run":
		n = 1
	case "find", "task templates", "task show", "task update", "repo status":
		n = -1
	case "", "help", "workspace init", "workspace list", "task list", "repo list", "check list", "check", "version", "update":
	case "workspace", "repo", "task":
		help = true
	default:
		fmt.Fprint(errOut, usage(language(requested)))
		return 2
	}
	if n != 0 {
		o.id = take()
	}
	if n == 2 {
		o.arg = take()
	}
	f := commonFlags(&requested, &help)
	f.StringVar(&o.root, "root", o.root, "explicit workspace root")
	f.BoolVar(&o.json, "json", o.json, "return JSON")
	assign := func(name, desc string, to **string) {
		f.Func(name, desc, func(v string) error { *to = &v; return nil })
	}
	switch o.command {
	case "find":
		f.StringVar(&o.filter.Kind, "kind", "", "capability type (domain, skill or tool)")
	case "update":
		f.BoolVar(&o.checkOnly, "check", false, "check GitHub for a stable release without installing it")
		f.BoolVar(&o.major, "major", false, "allow a major version upgrade")
	case "workspace init":
		f.StringVar(&o.id, "id", "", "stable workspace ID")
		f.StringVar(&o.name, "name", "", "workspace name")
	case "repo list", "repo path", "repo status":
		f.StringVar(&o.task, "task", "", "resolve checkouts for task ID")
	case "task list":
		f.BoolVar(&o.filter.Archived, "archived", false, "list archived tasks")
		f.StringVar(&o.filter.Parent, "parent", "", "direct children of ID")
		f.StringVar(&o.filter.Domain, "domain", "", "primary or related domain")
		f.StringVar(&o.filter.Query, "query", "", "match ID or title")
		f.StringVar(&o.filter.Kind, "kind", "", "match kind")
		f.StringVar(&o.filter.Status, "status", "", "match status")
	case "check":
		f.BoolVar(&o.git, "git", false, "verify checkouts and local data isolation with Git")
	case "task show":
		f.BoolVar(&o.filter.Archived, "archived", false, "read archived task by ID")
		f.BoolVar(&o.handoff, "handoff", false, "return handoff summary")
	case "task new", "task update":
		assign("parent", "parent task ID", &o.change.Parent)
		assign("domain", "primary domain ID", &o.change.Domain)
		assign("related", "comma-separated related domains", &o.change.Related)
		assign("task-copies", "required task checkout names", &o.change.TaskCopies)
		assign("repos", "comma-separated repository names", &o.change.Repos)
		assign("owner", "task owner", &o.change.Owner)
		if o.command == "task new" {
			f.StringVar(&o.filter.Kind, "kind", "general", "template kind")
		} else {
			assign("status", "planned, active, blocked, review, done", &o.change.Status)
			assign("next", "next action", &o.change.Next)
			f.StringVar(&o.change.IfMatch, "if-match", "", "expected card revision")
			f.BoolVar(&o.change.DryRun, "dry-run", false, "preview edited card")
		}
	}
	err := f.Parse(args)
	o.lang = language(requested)
	if err != nil {
		fmt.Fprintln(errOut, flagError(o.lang, err))
		return 2
	}
	if help || o.command == "help" {
		printHelp(out, f, o.lang, o.command)
		return 0
	}
	var empty string
	var checkSet bool
	f.Visit(func(x *flag.Flag) {
		if x.Name == "check" {
			checkSet = true
		}
		if x.Value.String() == "" && (x.Name == "id" || x.Name == "root" || x.Name == "if-match" || x.Name == "task" || x.Name == "kind" || o.command == "task list") {
			empty = x.Name
		}
	})
	switch {
	case empty != "":
		fmt.Fprintf(errOut, o.lang.Text("--%s cannot be empty\n", "--%s 不能为空\n"), empty)
		return 2
	case o.command == "task show" && o.filter.Archived && o.id == "", n > 0 && o.id == "" || n == 2 && o.arg == "":
		fmt.Fprintln(errOut, o.command, o.lang.Text("requires an ID or name and any required target", "需要指定 ID 或名称及相应目标"))
		return 2
	case f.NArg() != 0:
		fmt.Fprintln(errOut, "unexpected argument", f.Arg(0))
		return 2
	case o.command == "find" && o.filter.Kind != "" && o.filter.Kind != "domain" && o.filter.Kind != "skill" && o.filter.Kind != "tool":
		fmt.Fprintln(errOut, o.lang.Text("--kind must be domain, skill or tool", "--kind 只接受 domain、skill 或 tool"))
		return 2
	case o.command == "update" && (o.root != "" || (o.checkOnly && o.major) || (!o.checkOnly && (o.json || checkSet))):
		fmt.Fprintln(errOut, "wk update [--check [--json] | --major]")
		return 2
	case o.command == "check run" && o.json:
		fmt.Fprintln(errOut, o.lang.Text("check run does not support --json", "check run 不支持 --json"))
		return 2
	}
	if err = o.execute(out, errOut); err != nil {
		if errors.Is(err, invalidCheck) {
			return 1
		}
		var exit *exec.ExitError
		if errors.As(err, &exit) && exit.ExitCode() > 0 {
			return exit.ExitCode()
		}
		fmt.Fprintln(errOut, "wk:", o.lang.Error(err))
		return 1
	}
	return 0
}

var invalidCheck = errors.New("validation failed")

type response struct {
	WorkspaceID  string   `json:"workspaceId,omitempty"`
	Incomplete   bool     `json:"incomplete,omitempty"`
	Warnings     []string `json:"warnings,omitempty"`
	ValidCount   *int     `json:"validCount,omitempty"`
	InvalidCount *int     `json:"invalidCount,omitempty"`
	Schema       int      `json:"schemaVersion"`
	Version      string   `json:"version"`
	Root         string   `json:"root,omitempty"`
	Workspace    string   `json:"workspace,omitempty"`
	Result       any      `json:"result"`
}

func (o options) execute(out, errOut io.Writer) error {
	r := response{Schema: 2, Version: version}
	send := func(v any) error {
		r.Result = v
		if o.json {
			return json.NewEncoder(out).Encode(r)
		}
		return o.render(out, r)
	}
	if o.command == "version" {
		return send(version)
	}
	if o.command == "update" {
		result, err := update.Run(version, o.checkOnly, o.major)
		if err != nil {
			return err
		}
		return send(result)
	}
	cwd, err := os.Getwd()
	if err != nil {
		return err
	}
	start := cwd
	root := o.root
	if root != "" {
		cwd, err = filepath.Abs(root)
		if err != nil {
			return err
		}
		root = cwd
	} else if o.command == "workspace init" {
		root = cwd
	} else {
		root, err = workspace.Discover(cwd)
		if err != nil {
			return err
		}
	}
	if o.command == "workspace init" {
		if err := workspace.InitID(root, o.name, o.id, o.lang); err != nil {
			return err
		}
	}
	w, err := workspace.Open(root)
	if err != nil {
		return err
	}
	defer w.Close()
	w.Language = o.lang
	r.Root, r.Workspace, r.WorkspaceID = w.Root(), w.Name, w.ID
	loc, err := w.Location(cwd)
	if err != nil {
		return err
	}
	if (o.command == "task show" || o.command == "task update") && o.id == "" {
		o.id = workspace.TaskAt(loc)
		if o.id == "" {
			return errors.New(o.lang.Text("no current task. Specify ID", "没有当前任务，请指定 ID"))
		}
	}
	switch o.command {
	case "", "workspace init":
		v, err := w.View(loc)
		if err != nil {
			return err
		}
		return send(v)
	case "find":
		items, issues := w.Find(o.filter.Kind, o.id)
		if len(issues) > 0 {
			r.Incomplete = true
			for _, issue := range issues {
				r.Warnings = append(r.Warnings, issue.Path+" "+issue.Message)
			}
		}
		return send(items)
	case "workspace list", "workspace link", "workspace unlink":
		if o.command != "workspace list" {
			if err := w.Link(o.id, o.arg, o.command == "workspace unlink"); err != nil {
				return err
			}
		}
		return send(w.Linked())
	case "repo add", "repo remove":
		if err := w.Register(o.id, o.arg, o.command == "repo remove"); err != nil {
			return err
		}
		if w.Repositories == nil {
			w.Repositories = map[string]string{}
		}
		return send(w.Repositories)
	case "repo path", "repo list", "repo status":
		if o.task == "" {
			// Repeating the same --root from inside a task must not select
			// the shared checkout. Never inherit tasks from another workspace.
			if o.root != "" {
				if here, e := w.Location(start); e == nil {
					if strings.HasPrefix(here, "task/") || strings.HasPrefix(here, "archive/") {
						nearest, e := workspace.Discover(start)
						if e != nil || nearest != w.Root() {
							return errors.New("nested project: specify --task")
						}
						loc = here
					}
				} else if !errors.Is(e, workspace.ErrOutside) {
					return e
				}
			}
			o.task = workspace.TaskAt(loc)
			if strings.HasPrefix(loc, "archive/") || strings.HasPrefix(loc, "task/") && o.task == "" {
				return errors.New("specify an active task")
			}
		}
		repos, err := w.Checkouts(o.id, o.task, o.command == "repo status")
		if err != nil {
			return err
		}
		if o.command == "repo path" {
			if repos[0].State == "unavailable" {
				return errors.New(repos[0].Warning)
			}
			return send(repos[0].Path)
		}
		return send(repos)
	case "task templates":
		if o.id != "" {
			t, err := w.Template(o.id)
			if err != nil {
				return err
			}
			return send(t)
		}
		templates, err := w.Templates()
		if err != nil {
			return err
		}
		return send(templates)
	case "task list":
		list, err := w.Inventory(o.filter)
		if err != nil {
			return err
		}
		if len(list.Issues) > 0 || list.Protected {
			r.Incomplete = true
			invalid := len(list.Issues)
			r.ValidCount, r.InvalidCount = &list.Valid, &invalid
			if list.Protected {
				r.Warnings = append(r.Warnings, o.lang.Text("Excluded entries skipped", "已跳过受保护条目"))
			}
			for _, issue := range list.Issues {
				r.Warnings = append(r.Warnings, o.lang.Error(issue))
			}
		}
		return send(list.Tasks)
	case "task new":
		t, err := w.NewTask(o.id, o.filter.Kind, o.change)
		if err != nil {
			return err
		}
		return send(t)
	case "task archive", "task restore":
		t, err := w.Move(o.id, o.command == "task restore")
		if err != nil {
			return err
		}
		return send(t)
	case "task show":
		d, err := w.ReadDetail(o.id, !o.handoff, o.handoff, o.filter.Archived)
		if err != nil {
			return err
		}
		return send(d)
	case "task update":
		d, err := w.Update(o.id, o.change)
		if err != nil {
			return err
		}
		return send(d)
	case "check list":
		return send(w.CheckDescriptions())
	case "check run":
		return w.RunCheck(o.id, out, errOut)
	case "check":
		result := w.Validate(o.git)
		if err := send(result); err != nil {
			return err
		}
		if !result.OK {
			return invalidCheck
		}
		return nil
	}
	return errors.New("unknown command")
}

func (o options) render(out io.Writer, r response) error {
	var b strings.Builder
	l := o.lang.Text
	line := func(a ...any) { fmt.Fprintln(&b, a...) }
	capabilities := func(items []workspace.Capability) {
		for _, c := range items {
			if c.Kind == "domain" {
				line(c.Kind, c.ID, c.Description, c.Path)
				continue
			}
			domain := c.Domain
			if domain == "" {
				domain = l("shared", "公共")
			}
			line(c.Kind, c.ID, "["+domain+"]", c.Description, c.Path)
		}
	}
	task := func(t workspace.Task) {
		fmt.Fprintf(&b, "[%s] %s · %s (%s)  %s\n", o.label(t.Status), t.ID, t.Title, t.Kind, t.Path)
		if t.ParentID != "" {
			line(l("Parent", "父任务"), t.ParentID)
		}
		if t.Domain != "" || len(t.Related) > 0 {
			line(l("Domains", "领域"), t.Domain, strings.Join(t.Related, ", "))
		}
		if t.Owner != "" {
			line(l("Owner", "负责人"), t.Owner)
		}
		if t.Next != "" {
			line(l("Next", "下一步"), t.Next)
		}
	}
	repo := func(x workspace.Repository) {
		line(x.Name, x.ID, x.Path, o.label(x.State), x.Branch, x.Commit, x.Upstream, x.Difference, x.Warning)
	}
	summary := func(v *workspace.Summary) {
		if v == nil {
			return
		}
		value := func(text string) string {
			if text == "" {
				return l("Unconfirmed", "尚未确认")
			}
			return text
		}
		line(l("Goal", "目标"), value(v.Goal))
		line(l("Scope and authorization", "范围与授权"), value(v.Authorization))
		line(l("Current work", "本轮工作"), value(v.Current))
	}
	switch v := r.Result.(type) {
	case []workspace.LinkedWorkspace:
		for _, x := range v {
			line(x.Name, x.ID, x.Path, o.label(x.State))
		}
	case update.Result:
		switch {
		case v.Current == "dev":
			line(l("Development build. Install an official release first.", "开发构建，请先安装正式发行版。"))
		case v.Latest == "":
			line(l("No stable release found.", "暂无稳定版本。"))
		case v.Updated:
			line(l("Updated wk to", "wk 已升级至"), v.Latest)
		case !v.Available:
			line(l("No newer release.", "没有更新版本。"), v.Current)
		case v.Major:
			line(v.Current, "→", v.Latest, l("Review changes before using wk update --major.", "跨主版本，请先查看变更再决定是否运行 wk update --major。"))
		default:
			line(v.Current, "→", v.Latest, l("To install, run wk update.", "如需升级，运行 wk update。"))
		}
	case string:
		line(v)
	case []workspace.Capability:
		capabilities(v)
	case workspace.View:
		line("wk", r.Version, "·", r.Workspace, r.WorkspaceID, "·", r.Root)
		line(l("Scope", "范围"), v.Scope, v.Location)
		if v.Task != nil {
			task(*v.Task)
			line(l("Revision", "版本"), v.Revision)
			if v.Task.Next == "" {
				line(l("Next unconfirmed", "下一步尚未确认"))
			}
			summary(v.Summary)
		}
		for _, x := range v.Repos {
			repo(x)
		}
		for _, p := range v.Rules {
			line(l("Guide", "指引"), p)
		}
		for _, p := range v.Entries {
			line("  ", p)
		}
		capabilities(v.Capabilities)
		if v.MoreCapabilities {
			line(l("More capabilities available via wk find", "使用 wk find 查看更多能力"))
		}
		for _, w := range v.Warnings {
			line("!", w)
		}
		line(strings.Join(v.Commands, "  ·  "))
	case workspace.Detail:
		if v.Body != "" {
			b.WriteString(v.Body)
			break
		}
		task(v.Task)
		line(l("Revision", "版本"), v.Revision)
		summary(v.Summary)
		for _, s := range v.Related {
			line(s)
		}
		for _, s := range v.Handoff {
			line("-", s)
		}
		for _, s := range v.Warnings {
			line("!", s)
		}
	case workspace.Task:
		task(v)
	case []workspace.Task:
		for _, x := range v {
			task(x)
		}
	case []workspace.Repository:
		for _, x := range v {
			repo(x)
		}
	case []workspace.Template:
		for _, x := range v {
			line(x.Kind, x.Source, x.Description)
		}
	case workspace.Template:
		line(v.Kind, v.Source, v.Description)
		line(strings.Join(v.Dirs, " "), strings.Join(v.Files, " "))
		line(v.Instructions)
		line(v.Card)
	case map[string]string:
		for _, k := range slices.Sorted(maps.Keys(v)) {
			line(k, v[k])
		}
	case workspace.Validation:
		if v.OK && len(v.Findings) == 0 {
			line("OK")
		}
		for _, s := range v.Findings {
			line(s.Level, s.Code, s.Path, s.Message)
			line("  ", s.Suggestion)
		}
	}
	if r.Incomplete {
		if r.ValidCount != nil {
			line(l("Incomplete list", "清单不完整"), *r.ValidCount, l("valid", "有效"), *r.InvalidCount, l("invalid", "异常"))
		} else {
			line(l("Incomplete list", "清单不完整"))
		}
		for _, warning := range r.Warnings {
			line("!", warning)
		}
	}
	if b.Len() == 0 {
		line(l("No entries", "暂无条目"))
	}
	_, err := io.WriteString(out, b.String())
	return err
}
func main() { os.Exit(run(os.Args[1:], os.Stdout, os.Stderr)) }
