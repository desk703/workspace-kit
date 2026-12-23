package main

import (
	"context"
	"os/exec"
	"strings"
	"time"
)

// GUI-launched processes may have no POSIX locale. Query only the system
// language preference with a fixed OS utility, independent of the workspace.
func nativeLanguage() string {
	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, "/usr/bin/defaults", "read", "-g", "AppleLanguages")
	cmd.Dir = "/"
	output, err := cmd.Output()
	if err != nil {
		return "en"
	}
	first, _, _ := strings.Cut(string(output), ",")
	return strings.Trim(first, " \n\t\r\"()")
}
