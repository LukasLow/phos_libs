// Independent Go lexical POSIX comparison. filepath is Linux-native here.
package main

import (
	"fmt"
	"path"
	"path/filepath"
)

func main() {
	normalize := []string{"", "/", "///a//b/./../c/", "a/./..", "a/../../b", "../../a/../..", "/a/../..", "/../root", "./.env/../ä😀"}
	for _, v := range normalize {
		if path.Clean(v) != filepath.Clean(v) {
			panic("not Linux POSIX")
		}
		fmt.Printf("normalize|%q|%q\n", v, path.Clean(v))
	}
	for _, v := range [][2]string{{"/base", "a/../b/"}, {"/base/", ""}, {"", ""}, {"a", "/b"}} {
		if path.Join(v[0], v[1]) != filepath.Join(v[0], v[1]) {
			panic("not Linux POSIX")
		}
		fmt.Printf("join|%q|%q|%q\n", v[0], v[1], path.Join(v[0], v[1]))
	}
	for _, v := range [][2]string{{"/a/b/c", "/a/b"}, {"/a/x", "/a/b/c"}, {"/a/b/..", "/a"}, {"a/b", "a"}, {"../a", "b"}, {"/a", "a"}, {"/../a", "/"}} {
		result, err := filepath.Rel(v[1], v[0])
		fmt.Printf("relative|%q|%q|%q|%t\n", v[0], v[1], result, err != nil)
	}
	for _, v := range []string{"", "/", "a//b/./"} {
		head, tail := path.Split(v)
		fmt.Printf("split|%q|%q|%q\n", v, head, tail)
	}
}
