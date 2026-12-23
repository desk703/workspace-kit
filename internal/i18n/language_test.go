package i18n

import (
	"errors"
	"io/fs"
	"testing"
)

func TestWrappedDiagnostics(t *testing.T) {
	pathErr := &fs.PathError{Op: "open", Path: "工作区/sample", Err: fs.ErrNotExist}
	cause := Errorf("read: %w", "读取失败：%w", pathErr)
	args := []any{"sample", cause}
	err := Errorf("task %q: %w", "任务 %q：%w", args...)
	if !errors.Is(err, fs.ErrNotExist) || !errors.Is(err, cause) || args[1] != cause {
		t.Fatal("lost the original error")
	}
	if got := Chinese.Error(err); got != "任务 \"sample\"：读取失败：文件或目录不存在：工作区/sample" {
		t.Fatal(got)
	}
	if got := English.Error(err); got != "task \"sample\": read: "+pathErr.Error() {
		t.Fatal(got)
	}
	raw := errors.New("unknown check, 请保留原文")
	if Chinese.Error(raw) != raw.Error() {
		t.Fatal("rewrote an external error")
	}
}
