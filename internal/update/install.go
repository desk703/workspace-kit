package update

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"context"
	"errors"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"time"

	"github.com/desk703/workspace-kit/internal/i18n"
)

// Never extract paths supplied by an archive.
func unpack(data []byte, windows bool) ([]byte, error) {
	const limit = 64 << 20
	invalid := i18n.Errorf("expected a single wk executable", "压缩包应只含一个 wk 可执行文件")
	if windows {
		z, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
		if err != nil {
			return nil, err
		}
		if len(z.File) != 1 || z.File[0].Name != "wk.exe" || !z.File[0].Mode().IsRegular() {
			return nil, invalid
		}
		f, err := z.File[0].Open()
		if err != nil {
			return nil, err
		}
		defer f.Close()
		return readLimited(f, limit)
	}
	gz, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		return nil, err
	}
	defer gz.Close()
	tr := tar.NewReader(gz)
	h, err := tr.Next()
	if err != nil || h.Name != "wk" || h.Typeflag != tar.TypeReg {
		return nil, invalid
	}
	binary, err := readLimited(tr, limit)
	if err != nil {
		return nil, err
	}
	if _, err = tr.Next(); err != io.EOF {
		return nil, invalid
	}
	return binary, nil
}

func verifyVersion(path, want string) error {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	out, err := exec.CommandContext(ctx, path, "version").Output()
	if err != nil || strings.TrimSpace(string(out)) != want {
		return i18n.Errorf("cannot verify wk %s", "无法验证 wk %s", want)
	}
	return nil
}

func replace(path string, original os.FileInfo, binary []byte, current, next string) error {
	dir, err := os.MkdirTemp(filepath.Dir(path), ".wk-upgrade-")
	if err != nil {
		return err
	}
	cleanup := true
	defer func() {
		if cleanup {
			os.RemoveAll(dir)
		}
	}()
	staged := filepath.Join(dir, "wk.exe")
	if err = os.WriteFile(staged, binary, 0700); err != nil {
		return err
	}
	if err = verifyVersion(staged, next); err != nil {
		return err
	}
	if err = os.Chmod(staged, original.Mode().Perm()); err != nil {
		return err
	}

	lock := path + ".update.lock"
	if err = os.Mkdir(lock, 0700); err != nil {
		return err
	}
	defer os.Remove(lock)
	info, err := os.Lstat(path)
	if err != nil || !os.SameFile(info, original) {
		return i18n.Errorf("wk changed during update", "升级期间 wk 已改变")
	}
	if err = verifyVersion(path, current); err != nil {
		return err
	}
	if runtime.GOOS != "windows" {
		return os.Rename(staged, path)
	}
	// Windows cannot replace a running image. Move it aside before swapping.
	backup := filepath.Join(dir, "previous.exe")
	if err = os.Rename(path, backup); err != nil {
		return err
	}
	if err = os.Rename(staged, path); err != nil {
		if restore := os.Rename(backup, path); restore != nil {
			cleanup = false
			return errors.Join(err, i18n.Errorf("restore wk from %s: %w", "请从 %s 恢复 wk：%w", backup, restore))
		}
		return err
	}
	return nil
}
