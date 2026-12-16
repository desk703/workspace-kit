// Command wk manages a local Workspace Kit directory.
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"maps"
	"os"
	"slices"
	"strings"

	"github.com/desk703/workspace-kit/internal/workspace"
)

const version = "0.2.0"
const usage = `Workspace Kit · wk [command] [--root DIR] [--json]

  prime          Counts and up to five open tasks
  task list      All task cards, including done and unknown
  inspect        Show workflow, guide, repositories, skill paths and check commands
  init           Create workspace-kit.json in an existing directory
  task new ID    Create a new task directory and TASK.md
  check run ID   Execute a trusted check from configuration (no --json)
  version        Print CLI version

Defaults to the current directory. Reading needs no setup.
`

func run(args []string, out, errOut io.Writer) int {
	if len(args) == 0 || args[0] == "help" || args[0] == "--help" || args[0] == "-h" {
		fmt.Fprint(out, usage)
		return 0
	}
	command, args := args[0], args[1:]
	if (command == "task" || command == "check") && len(args) > 0 {
		command += " " + args[0]
		args = args[1:]
	}
	var id string
	switch command {
	case "task new", "check run":
		if len(args) == 0 || strings.HasPrefix(args[0], "-") {
			fmt.Fprint(errOut, usage)
			return 2
		}
		id, args = args[0], args[1:]
	case "prime", "task list", "inspect", "version", "init":
	default:
		fmt.Fprint(errOut, usage)
		return 2
	}
	flags := flag.NewFlagSet("wk", flag.ContinueOnError)
	flags.SetOutput(errOut)
	root := flags.String("root", ".", "workspace directory")
	asJSON := flags.Bool("json", false, "emit one JSON object")
	if err := flags.Parse(args); err != nil {
		if err == flag.ErrHelp {
			return 0
		}
		return 2
	}
	if flags.NArg() != 0 || *root == "" || (command == "check run" && *asJSON) {
		fmt.Fprint(errOut, usage)
		return 2
	}
	if err := execute(command, id, *root, *asJSON, out, errOut); err != nil {
		fmt.Fprintln(errOut, "wk:", err)
		return 1
	}
	return 0
}

func execute(command, id, root string, asJSON bool, out, errOut io.Writer) error {
	printResult := func(data any, text string) error {
		if asJSON {
			return json.NewEncoder(out).Encode(data)
		}
		_, err := io.WriteString(out, text)
		return err
	}
	switch command {
	case "version":
		return printResult(map[string]any{"schemaVersion": 1, "version": version}, "wk "+version+"\n")
	case "init":
		if err := workspace.Init(root); err != nil {
			return err
		}
		return printResult(map[string]any{"schemaVersion": 1, "path": "workspace-kit.json"}, "Created workspace-kit.json\n")
	}
	w, err := workspace.Open(root)
	if err != nil {
		return err
	}
	defer w.Close()
	switch command {
	case "inspect":
		inv, err := w.Inspect()
		if err != nil {
			return err
		}
		return printResult(inv, formatInventory(inv))
	case "check run":
		return w.RunCheck(id, out, errOut)
	case "task new":
		task, err := w.NewTask(id)
		if err != nil {
			return err
		}
		return printResult(map[string]any{"schemaVersion": 1, "task": task}, fmt.Sprintf("Created %q\n", task.Path))
	default:
		report, err := w.Tasks()
		if err != nil {
			return err
		}
		if command == "prime" {
			report = report.Prime()
		}
		return printResult(report, formatReport(report, command == "prime"))
	}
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
	if report.Guide != "" {
		fmt.Fprintf(&text, "Guide  %q\n", report.Guide)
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
		if task.Next != "" {
			fmt.Fprintf(&text, "  → %s", task.Next)
		}
		fmt.Fprintln(&text)
	}
	return text.String()
}
func main() { os.Exit(run(os.Args[1:], os.Stdout, os.Stderr)) }
