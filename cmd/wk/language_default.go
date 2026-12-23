//go:build !darwin && !windows

package main

func nativeLanguage() string { return "en" }
