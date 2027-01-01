// Independent comparisons on a POSIX host. No process environment reads.
package main

import (
	"fmt"
	"os"
	"path/filepath"
)

func expect(got, want string) {
	if got != want {
		panic(fmt.Sprintf("got %q, want %q", got, want))
	}
}

func main() {
	if filepath.Separator != '/' {
		panic("requires a POSIX host")
	}
	expect(filepath.Join("/src/lib", "../文"), "/src/文")
	// Unlike Legacy's AboveRoot, Clean clamps at the root.
	expect(filepath.Join("/a", "../.."), "/")
	rel, err := filepath.Rel("/a/c", "/a/../b")
	if err != nil {
		panic(err)
	}
	expect(rel, "../../b")
	values := map[string]string{"ROOT": "/文", "EMPTY": "", "A_2": "$ROOT"}
	expand := func(key string) string { return values[key] }
	expect(os.Expand("$ROOT/$EMPTY/x", expand), "/文//x")
	expect(os.Expand("x/$NO", expand), "x/")
	expect(os.Expand("$A_2", expand), "$ROOT")
	// Go also recognizes braced names. Legacy leaves those literal.
	expect(os.Expand("${ROOT}", expand), "/文")
	raw := string([]byte{47, 255, 47, 128})
	expect(filepath.Clean(raw), raw)
	fmt.Println("8 independent context comparisons passed")
}
