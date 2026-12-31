// Optional independent Linux and macOS reference for std:os.
// All lookup processes receive an explicit, purely synthetic environment.
package main

import (
	"bytes"
	"encoding/hex"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"unicode/utf8"
)

const key = "PHOS_TEST_ENV_LOOKUP_9812"
const prefix = "prefix trap"

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, format+"\n", args...)
	os.Exit(1)
}

// This mode is executed as a child with the same environment as Legacy.
// It reads only the listed synthetic names, never os.Environ.
func lookup(name string) {
	value, ok := os.LookupEnv(name)
	if !ok {
		if value != "" {
			fail("LookupEnv returned a value with present=false")
		}
		fmt.Println("absent")
		return
	}
	fmt.Printf("present utf8=%t hex=%x\n", utf8.ValidString(value), []byte(value))
}

func lookupChild() {
	for _, name := range []string{key, "", "A=B", "A\x00B", "A", key, "="} {
		lookup(name)
	}
}

func run(binary string, args, environment []string) string {
	cmd := exec.Command(binary, args...)
	// Assign, do not append to the current process environment.
	cmd.Env = environment
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	stdout, err := cmd.Output()
	if err != nil || stderr.Len() != 0 {
		fail("synthetic child failed: %v: %s", err, stderr.String())
	}
	return string(stdout)
}

func present(value string, valid bool) string {
	return fmt.Sprintf("present utf8=%t hex=%s", valid, hex.EncodeToString([]byte(value)))
}

func main() {
	if runtime.GOOS != "linux" && runtime.GOOS != "darwin" {
		fail("this optional OS-byte comparison is scoped to Linux and macOS")
	}
	if len(os.Args) == 2 && os.Args[1] == "--lookup" {
		lookupChild()
		return
	}
	if len(os.Args) != 3 {
		fail("usage: go run check.go /absolute/path/to/legacy-dev /absolute/path/to/legacy-prod")
	}
	for _, path := range os.Args[1:] {
		if !filepath.IsAbs(path) {
			fail("provide absolute paths to the compiled Legacy children")
		}
	}
	self, err := os.Executable()
	if err != nil {
		fail("locating reference executable: %v", err)
	}

	scenarios := []struct {
		name       string
		set        bool
		value      string
		goWant     string
		legacyWant string
	}{
		{"missing", false, "", "absent", "Ok(None)"},
		{"present empty", true, "", present("", true), "Ok(Some(\"\"))"},
		{"present Unicode", true, "  ä😀=value  ", present("  ä😀=value  ", true), "Ok(Some(\"  ä😀=value  \"))"},
		{"present non-UTF-8", true, "dummy\xffvalue", present("dummy\xffvalue", false), "Err(InvalidUnicode)"},
		{"missing again", false, "", "absent", "Ok(None)"},
	}

	for _, test := range scenarios {
		// The valid prefix is deliberate. Neither an equal sign nor NUL
		// in a queried name may accidentally read the variable named A.
		environment := []string{"A=" + prefix}
		if test.set {
			environment = append(environment, key+"="+test.value)
		}
		goWant := test.goWant + "\n" + strings.Repeat("absent\n", 3) +
			present(prefix, true) + "\n" + test.goWant + "\nabsent\n"
		gotGo := run(self, []string{"--lookup"}, environment)
		if gotGo != goWant {
			fail("Go LookupEnv %s: got %q; want %q", test.name, gotGo, goWant)
		}
		legacyWant := test.legacyWant + "\n" + strings.Repeat("Err(InvalidName)\n", 3) +
			"Ok(Some(\"prefix trap\"))\n" + test.legacyWant + "\n1\n"
		for index, binary := range os.Args[1:] {
			profile := []string{"dev", "prod"}[index]
			if got := run(binary, nil, environment); got != legacyWant {
				fail("Legacy %s %s: got %q; want %q", profile, test.name, got, legacyWant)
			}
		}
		fmt.Printf("%s: Go %s; Legacy %s (Dev/Prod)\n", test.name, test.goWant, test.legacyWant)
	}
	fmt.Println("invalid names (empty, A=B, A\\0B, =): Go absent; Legacy typed InvalidName; valid A unchanged")
}
