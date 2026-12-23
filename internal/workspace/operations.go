package workspace

import (
	"errors"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path"

	"github.com/desk703/workspace-kit/internal/i18n"
)

type Inventory struct {
	TaskTemplate       string            `json:"taskTemplate,omitempty"`
	RepositoryManifest string            `json:"repositoryManifest,omitempty"`
	Exclude            []string          `json:"exclude,omitempty"`
	SchemaVersion      int               `json:"schemaVersion"`
	Workspace          string            `json:"workspace"`
	Workflow           string            `json:"workflow,omitempty"`
	Guide              string            `json:"guide,omitempty"`
	TasksDir           string            `json:"tasksDir"`
	Skills             []string          `json:"skills"`
	Repositories       map[string]string `json:"repositories"`
	Checks             map[string]Check  `json:"checks"`
}

// Inspect lists entry files, without loading instructions or running checks.
func (w *Workspace) Inspect() (Inventory, error) {
	inv := Inventory{SchemaVersion: 1, Workspace: brief(w.Name), Workflow: w.Workflow, Guide: w.Guide,
		TasksDir: w.taskDir(), Skills: []string{}, Checks: w.Checks,
		TaskTemplate: w.TaskTemplate, RepositoryManifest: w.RepositoryManifest, Exclude: w.Exclude,
	}
	repos, err := w.repositories(nil)
	if err != nil {
		return inv, err
	}
	inv.Repositories = repos
	if w.TaskTemplate != "" {
		if _, _, err := w.newCard("preview", nil); err != nil {
			return inv, err
		}
	}
	if inv.Checks == nil {
		inv.Checks = map[string]Check{}
	}
	if err := w.directory(w.SkillsDir, false); err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return inv, nil
		}
		return inv, err
	}
	dirs, err := fs.ReadDir(w.root.FS(), w.SkillsDir)
	if errors.Is(err, fs.ErrNotExist) {
		return inv, nil
	}
	if err != nil {
		return inv, err
	}
	for _, d := range dirs {
		if w.excluded(d.Name()) || !d.IsDir() || d.Name()[0] == '.' {
			continue
		}
		name := path.Join(w.SkillsDir, d.Name(), "SKILL.md")
		info, err := w.root.Lstat(name)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return inv, err
		}
		if info.Mode().IsRegular() {
			inv.Skills = append(inv.Skills, name)
		}
	}
	return inv, nil
}

// RunCheck executes one explicitly selected local check.
func (w *Workspace) RunCheck(id string, stdout, stderr io.Writer) error {
	check, ok := w.Checks[id]
	if !ok {
		return i18n.Errorf("unknown check %q", "未声明检查项 %q", id)
	}
	cmd := exec.Command(check.Command[0], check.Command[1:]...)
	cmd.Dir = w.root.Name()
	cmd.Stdout, cmd.Stderr = stdout, stderr
	return cmd.Run()
}

func createFile(root *os.Root, name, content string) error {
	f, err := root.OpenFile(name, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0644)
	if err != nil {
		return err
	}
	_, writeErr := io.WriteString(f, content)
	return errors.Join(writeErr, f.Close())
}

// Init never modifies an existing agent file or workspace configuration.
func Init(dir string) error {
	root, err := os.OpenRoot(dir)
	if err != nil {
		return err
	}
	defer root.Close()
	return createFile(root, configFile, "{\n  \"schemaVersion\": 1\n}\n")
}

func (w *Workspace) NewTask(id string) (Task, error) {
	return w.NewTaskWithKind(id, nil)
}

func (w *Workspace) NewTaskWithKind(id string, kind *string) (Task, error) {
	dir, err := w.taskPath(id)
	if err != nil {
		return Task{}, err
	}
	if !validID.MatchString(path.Base(id)) {
		return Task{}, i18n.Errorf("invalid task id %q", "任务 ID %q 无效", id)
	}
	body, task, err := w.newCard(id, kind)
	if err != nil {
		return Task{}, err
	}
	task.locate(id, dir)
	if task.ParentID != "" {
		// Never re-create a missing parent while making the child container.
		if err := w.root.Mkdir(path.Dir(dir), 0755); err != nil && !errors.Is(err, fs.ErrExist) {
			return Task{}, err
		}
	}
	if err := w.directory(path.Dir(dir), task.ParentID == ""); err != nil {
		return Task{}, err
	}
	if err := w.root.Mkdir(dir, 0755); err != nil {
		return Task{}, err
	}
	local := path.Join(dir, "local")
	if err := w.root.Mkdir(local, 0755); err != nil {
		w.root.Remove(dir)
		return Task{}, err
	}
	if err := createFile(w.root, task.Path, body); err != nil {
		w.root.Remove(local)
		w.root.Remove(dir)
		return Task{}, err
	}
	return task, nil
}
