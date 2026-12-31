// Independent Go path and Linux filepath outputs for the common POSIX fixtures.
// Windows filepath semantics must be checked via portable oracle/source, not this binary.
package main

import (
	"fmt"
	"path"
	"path/filepath"
)

func main() {
	inputs := []string{"", "/", "//", "///a//b/", "a/./..", ".", "../..", "/../root/.",
		"a/.env", "archive.tar.gz", "file.", "..hidden", "dir/ä😀.é", "C:\\rel\\file.txt"}
	for _, input := range inputs {
		if path.IsAbs(input) != filepath.IsAbs(input) || path.Base(input) != filepath.Base(input) || path.Ext(input) != filepath.Ext(input) {
			panic("POSIX path/filepath mismatch; run on Linux")
		}
		fmt.Printf("%q|%t|%q|%q|%q\n", input, path.IsAbs(input), path.Base(input), path.Ext(input), path.Dir(input))
	}
}
