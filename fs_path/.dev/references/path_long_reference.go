// Independent lexical checks using Go stdlib, no filesystem access to path strings.
package main

import (
	"fmt"
	"path"
	"path/filepath"
	"strings"
)

func check(got, want string) {
	if got != want {
		panic(fmt.Sprintf("got %q, want %q", got, want))
	}
}

func main() {
	items := make([]string, 256)
	for i := range items {
		items[i] = fmt.Sprintf("文%d", i)
	}
	retained := strings.Join(items, "/")
	cancels := strings.Repeat("gone/.././", 256)
	unresolved := strings.Repeat("../", 256)
	check(path.Clean(retained+"/"+cancels+"end/"), retained+"/end")
	check(path.Clean(unresolved+cancels+"end"), unresolved+"end")
	check(path.Clean(cancels), ".")
	// Go Clean clamps a rooted overrun; Legacy deliberately rejects it.
	check(path.Clean("/"+cancels+"../end"), "/end")
	relative, err := filepath.Rel("/"+retained+"/base", "/"+retained+"/"+cancels+"target")
	if err != nil {
		panic(err)
	}
	check(relative, "../target")
	if !filepath.IsLocal(retained + "/../end") {
		panic("expected normalizable local path in Go")
	}
	// Legacy restrictive relative form rejects the raw parent component instead.
	fmt.Println("Go: 6 long-chain/shared-or-deliberate-difference assertions passed")
}
