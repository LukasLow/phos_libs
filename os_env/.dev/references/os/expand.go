// Independent expansion oracle. Resolve from a map, never from os.Getenv.
package main

import (
	"fmt"
	"os"
	"os/exec"
	"strings"
)

func main() {
	if len(os.Args) != 3 {
		panic("expected dev and prod executables")
	}
	entries := map[string]string{"EMPTY": "", "A": "a=b", "A1": "$A", "A_": "ä", "ä": "🚀"}
	env := make([]string, 0, len(entries))
	for k, v := range entries {
		env = append(env, k+"="+v)
	}
	// $1, $$, malformed braces and invalid names have separate Legacy rules.
	parts := []string{"", "literal", "$A", "${A}", "$A1", "$EMPTY", "$A_", "${ä}", "$ABSENT", "${ABSENT}"}
	var cases []string
	var expected strings.Builder
	for _, left := range parts {
		for _, right := range parts {
			pattern := left + "📚" + right
			cases = append(cases, pattern)
			for _, policy := range []string{"empty", "keep", "fail"} {
				missing := false
				cursor := 0
				value := os.Expand(pattern, func(key string) string {
					index := cursor + strings.IndexByte(pattern[cursor:], '$')
					cursor = index + 1 + len(key)
					if pattern[index+1] == '{' {
						cursor += 2
					}
					if v, ok := entries[key]; ok {
						return v
					}
					missing = true
					if policy == "keep" {
						return pattern[index:cursor]
					}
					return ""
				})
				if missing && policy == "fail" {
					fmt.Fprintln(&expected, "Err(Missing)")
				} else {
					fmt.Fprintf(&expected, "Ok(%q)\n", value)
				}
			}
		}
	}
	for _, program := range os.Args[1:] {
		child := exec.Command(program, cases...)
		child.Env = env
		got, err := child.CombinedOutput()
		if err != nil || string(got) != expected.String() {
			panic("different expansion result")
		}
	}
	fmt.Println("PASS 100 templates × 3 missing-variable policies × 2 profiles")
}
