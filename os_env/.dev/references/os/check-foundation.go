// Independent Linux and macOS reference for read-only OS foundation. Only synthetic
// child environments are enumerated; no parent environment is read or forwarded.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"unicode/utf8"
)

type result struct {
	Environment                 []string
	ValidUnicode                bool
	Home, Cache, Temp, Cwd, Exe string
	HomeError, CacheError       bool
	OS, Arch                    string
	Args                        []string
}

func fail(message string) { fmt.Fprintln(os.Stderr, message); os.Exit(1) }

func child() {
	entries := os.Environ()
	sort.Strings(entries)
	valid := true
	for _, entry := range entries {
		valid = valid && utf8.ValidString(entry)
	}
	home, homeErr := os.UserHomeDir()
	cache, cacheErr := os.UserCacheDir()
	cwd, err := os.Getwd()
	if err != nil {
		fail("synthetic reference cwd unavailable")
	}
	exe, err := os.Executable()
	if err != nil {
		fail("synthetic reference executable unavailable")
	}
	// Never serialize undecodable bytes as lossy Unicode.
	if !valid {
		entries = nil
	}
	if !utf8.ValidString(home) {
		home = ""
	}
	if !utf8.ValidString(cache) {
		cache = ""
	}
	if err := json.NewEncoder(os.Stdout).Encode(result{
		Environment: entries, ValidUnicode: valid, Home: home, Cache: cache,
		Temp: os.TempDir(), Cwd: cwd, Exe: exe, HomeError: homeErr != nil,
		CacheError: cacheErr != nil, OS: runtime.GOOS, Arch: runtime.GOARCH,
		Args: os.Args[2:],
	}); err != nil {
		fail("encode synthetic reference")
	}
}

func run(binary, cwd string, args, environment []string) []byte {
	cmd := exec.Command(binary, args...)
	cmd.Dir = cwd
	cmd.Env = environment // replace, never inherit
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	out, err := cmd.Output()
	if err != nil || stderr.Len() != 0 {
		fail("synthetic child failed; no environment logged")
	}
	return out
}

func main() {
	if runtime.GOOS != "linux" && runtime.GOOS != "darwin" {
		fail("Linux and macOS reference")
	}
	if len(os.Args) > 1 && os.Args[1] == "--child" {
		child()
		return
	}
	if len(os.Args) != 3 {
		fail("usage: check-foundation DEV PROD (absolute paths)")
	}
	self, err := os.Executable()
	if err != nil {
		fail("reference executable unavailable")
	}
	for _, binary := range os.Args[1:] {
		if !filepath.IsAbs(binary) {
			fail("absolute binary paths required")
		}
		cwd := filepath.Dir(binary)
		args := []string{"arg with spaces", "ä😀", "$literal"}
		scenarios := [][]string{
			{"Z=ä😀=value", "A=", "HOME=/synthetic/home space", "TMPDIR=/synthetic/tmp", "XDG_CACHE_HOME=/synthetic/cache"},
			{"HOME=/synthetic/home space", "TMPDIR=/synthetic/tmp"},
			{"HOME=", "TMPDIR=/synthetic/tmp", "XDG_CACHE_HOME="},
			{"HOME=relative", "TMPDIR=relative", "XDG_CACHE_HOME=relative"},
			{"HOME=/synthetic/home", "TMPDIR=/synthetic/tmp", "BAD=dummy\xffvalue"},
		}
		for index, environment := range scenarios {
			var ref result
			if err := json.Unmarshal(run(self, cwd, append([]string{"--child"}, args...), environment), &ref); err != nil {
				fail("decode synthetic reference")
			}
			lines := strings.SplitN(strings.TrimSuffix(string(run(binary, cwd, args, environment)), "\n"), "\n", 9)
			if len(lines) != 9 {
				fail("unexpected Legacy line count")
			}
			require := func(got, want string) {
				if got != want {
					fail(fmt.Sprintf("synthetic scenario %d mismatch", index))
				}
			}
			if ref.ValidUnicode {
				entries := make([]string, 0, len(ref.Environment))
				for _, entry := range ref.Environment {
					name, value, ok := strings.Cut(entry, "=")
					if !ok {
						fail("invalid synthetic Go environment entry")
					}
					entries = append(entries, fmt.Sprintf("EnvEntry { name: %q, value: %q }", name, value))
				}
				require(lines[0], "Ok(["+strings.Join(entries, ", ")+"])")
			} else {
				require(lines[0], "Err(InvalidUnicode)")
			}
			require(lines[1], fmt.Sprintf("Ok(%q)", ref.Cwd))
			// Go and Legacy run different executables. Verify Legacy's own path.
			if !filepath.IsAbs(lines[8]) {
				fail("reported Legacy executable must be absolute")
			}
			reported, reportedErr := os.Stat(lines[8])
			expected, expectedErr := os.Stat(binary)
			if reportedErr != nil || expectedErr != nil || !os.SameFile(reported, expected) {
				fail("reported Legacy executable has wrong file identity")
			}
			require(lines[2], fmt.Sprintf("Ok(%q)", lines[8]))
			if ref.HomeError {
				require(lines[3], "Err(Missing)")
			} else if !filepath.IsAbs(ref.Home) {
				require(lines[3], "Err(NotAbsolute)")
			} else {
				require(lines[3], fmt.Sprintf("Ok(%q)", ref.Home))
			}
			if index == 3 {
				require(lines[4], "Err(NotAbsolute)")
			} else if ref.CacheError {
				require(lines[4], "Err(Missing)")
			} else {
				require(lines[4], fmt.Sprintf("Ok(%q)", ref.Cache))
			}
			if !filepath.IsAbs(ref.Temp) {
				require(lines[5], "Err(NotAbsolute)")
			} else {
				require(lines[5], fmt.Sprintf("Ok(%q)", ref.Temp))
			}
			if ref.OS == "darwin" {
				ref.OS = "macos"
			}
			arch := ref.Arch
			if arch == "amd64" {
				arch = "x86_64"
			} else if arch == "arm64" {
				arch = "aarch64"
			}
			require(lines[6], fmt.Sprintf("Platform { os: %q, arch: %q, family: \"unix\" }", ref.OS, arch))
			require(lines[7], "Ok([\"arg with spaces\", \"ä😀\", \"$literal\"])")
		}
	}
	fmt.Println("PASS independent Go reference: 5 synthetic environments × 2 profiles; snapshot, paths, args, platform and typed differences")
}
