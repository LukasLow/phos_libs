// Independent optional policy oracle, no Legacy process provider.
package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
)

type entry struct{ name, value string }
type spec struct {
	program, cwd   string
	argv           []string
	env            []entry
	stdout, stderr int64
}

func fail(n string) string { return "Err(" + n + ")" }

const ok = "Ok(true)"

func envPolicy(entries []entry, family string) string {
	if family != "unix" && family != "windows" {
		return fail("UnsupportedPlatform")
	}
	for _, e := range entries {
		if e.name == "" || strings.ContainsAny(e.name, "=\x00") {
			return fail("InvalidEnvironmentName")
		}
		if family == "windows" {
			for _, r := range e.name {
				if r > 127 {
					return fail("UnsupportedEnvironmentName")
				}
			}
		}
		if strings.ContainsRune(e.value, 0) {
			return fail("InvalidEnvironmentValue")
		}
	}
	seen := map[string]bool{}
	for _, e := range entries {
		key := e.name
		if family == "windows" {
			key = strings.ToLower(key)
		}
		if seen[key] {
			return fail("DuplicateEnvironmentName")
		}
		seen[key] = true
	}
	return ok
}
func policy(s spec, family string) string {
	if family != "unix" && family != "windows" {
		return fail("UnsupportedPlatform")
	}
	if !filepath.IsAbs(s.program) || strings.ContainsRune(s.program, 0) {
		return fail("InvalidProgram")
	}
	if family == "windows" && !strings.EqualFold(filepath.Ext(s.program), ".exe") {
		return fail("UnsupportedExecutable")
	}
	if !filepath.IsAbs(s.cwd) || strings.ContainsRune(s.cwd, 0) {
		return fail("InvalidWorkingDirectory")
	}
	for _, a := range s.argv {
		if strings.ContainsRune(a, 0) {
			return fail("InvalidArgument")
		}
	}
	if result := envPolicy(s.env, family); result != ok {
		return result
	}
	if s.stdout < 0 || s.stderr < 0 {
		return fail("InvalidOutputLimit")
	}
	return ok
}
func expected() string {
	family, program, cwd := "unix", "/synthetic/missing helper", "/synthetic/path space"
	if runtime.GOOS == "windows" {
		family, program, cwd = "windows", "C:/synthetic/missing helper.EXE", "C:/synthetic/path space"
	}
	nul := "A\x00B"
	s := spec{program: program, cwd: cwd, argv: []string{"", "a b", "$HOME", "; literal", "ä😀"}, env: []entry{{"A", ""}, {"Z", "ä😀=value"}}, stdout: 0, stderr: 9223372036854775807}
	rows := []string{policy(s, family), "5 2 2 0 9223372036854775807"}
	check := func() { rows = append(rows, policy(s, family)) }
	for _, value := range []string{"worker", "", program + nul} {
		s.program = value
		check()
	}
	s.program = program
	for _, value := range []string{"relative", "", cwd + nul} {
		s.cwd = value
		check()
	}
	s.cwd = cwd
	s.argv = []string{nul}
	check()
	s.argv = nil
	for _, entries := range [][]entry{{{"", "secret fixture"}}, {{"A=B", "secret fixture"}}, {{nul, "secret fixture"}}, {{"A", nul}}, {{"A", "1"}, {"A", "2"}}} {
		s.env = entries
		check()
	}
	s.env = nil
	s.stdout = -1
	check()
	s.stdout = 0
	s.stderr = -1
	check()
	s.stderr = 0
	check()
	rows = append(rows, envPolicy(nil, "unix"), envPolicy(nil, "windows"), envPolicy(nil, "unknown"))
	pairs := []entry{{"Path", "a"}, {"PATH", "b"}}
	rows = append(rows, envPolicy(pairs, "unix"), envPolicy(pairs, "windows"), envPolicy([]entry{{"ä", "unicode"}}, "unix"), envPolicy([]entry{{"ä", "unicode"}}, "windows"), envPolicy([]entry{{"PATH", ""}, {"PATHEXT", "a=b"}}, "windows"), envPolicy([]entry{{"=C:", "not inherited"}}, "windows"), envPolicy([]entry{{"A", nul}}, "windows"), `Ok(Some("synthetic parent A"))`)
	return strings.Join(rows, "\n") + "\n"
}
func main() {
	if len(os.Args) < 2 {
		panic("provide actual compiled Dev/Prod fixture paths")
	}
	root, err := os.MkdirTemp("", "legacy-process-policy-")
	if err != nil {
		panic(err)
	}
	defer os.RemoveAll(root)
	want := expected()
	for _, name := range os.Args[1:] {
		binary, err := filepath.Abs(name)
		if err != nil {
			panic(err)
		}
		cmd := exec.Command(binary)
		cmd.Dir = root
		cmd.Env = []string{"A=synthetic parent A"}
		output, err := cmd.Output()
		if err != nil || string(output) != want {
			panic("independent policy mismatch in synthetic fixture")
		}
		fmt.Printf("%s: %d rows match independent Go policy\n", filepath.Base(binary), strings.Count(want, "\n"))
	}
}
