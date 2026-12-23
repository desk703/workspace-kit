// Package i18n keeps built-in messages separate from user-provided data.
package i18n

import (
	"errors"
	"fmt"
	"io/fs"
	"slices"
)

type Language uint8

const (
	English Language = iota
	Chinese
)

func (l Language) Text(en, zh string) string {
	if l == Chinese {
		return zh
	}
	return en
}

// Keep the original error chain available for errors.Is and errors.As.
// Only translate our own templates, never search and replace formatted text.
type diagnostic struct {
	english error
	chinese string
}

func (d *diagnostic) Error() string { return d.english.Error() }
func (d *diagnostic) Unwrap() error { return d.english }

func Errorf(en, zh string, args ...any) error {
	original := fmt.Errorf(en, args...)
	args = slices.Clone(args)
	for i, v := range args {
		if err, ok := v.(error); ok {
			args[i] = errors.New(Chinese.Error(err))
		}
	}
	return &diagnostic{original, fmt.Errorf(zh, args...).Error()}
}

func (l Language) Error(err error) string {
	if l == Chinese {
		switch e := err.(type) {
		case *diagnostic:
			return e.chinese
		case *fs.PathError:
			switch {
			case errors.Is(err, fs.ErrNotExist):
				return fmt.Sprintf("文件或目录不存在：%s", e.Path)
			case errors.Is(err, fs.ErrExist):
				return fmt.Sprintf("文件或目录已存在：%s", e.Path)
			case errors.Is(err, fs.ErrPermission):
				return fmt.Sprintf("没有访问权限：%s", e.Path)
			}
		}
	}
	return err.Error()
}
