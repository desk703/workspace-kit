package main

import "syscall"

func nativeLanguage() string {
	getLanguage := syscall.NewLazyDLL("kernel32.dll").NewProc("GetUserDefaultUILanguage")
	if getLanguage.Find() == nil {
		id, _, _ := getLanguage.Call()
		// The low ten bits of a LANGID identify the primary language.
		if id&0x3ff == 0x04 {
			return "zh"
		}
	}
	return "en"
}
