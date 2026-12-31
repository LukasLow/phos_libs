// Independent raw component decomposition with owned component strings.
package main

import (
	"fmt"
	"os"
	"runtime"
	"strings"
	"time"
)

func main() {
	raw, err := os.ReadFile(os.Args[1])
	if err != nil {
		panic(err)
	}
	s := string(raw)
	windows := os.Args[2] == "windows"
	if windows {
		if !strings.HasPrefix(s, "C:/") {
			panic("not drive fixture")
		}
		s = s[2:]
	}
	sep := func(r rune) bool { return r == '/' || (windows && r == '\\') }
	runtime.GC()
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	begin := time.Now()
	if strings.ContainsRune(s, 0) {
		panic("invalid NUL")
	}
	parts := strings.FieldsFunc(s, sep)
	for i := range parts {
		parts[i] = strings.Clone(parts[i])
	}
	elapsed := time.Since(begin)
	runtime.ReadMemStats(&after)
	payload := 0
	for _, part := range parts {
		payload += len(part)
	}
	fmt.Printf("%s,%d,%d,-1,%d,%d,%d\n", os.Args[3], elapsed.Nanoseconds(), after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, len(parts), payload)
}
