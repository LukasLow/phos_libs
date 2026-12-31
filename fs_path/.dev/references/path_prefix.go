package main

import (
    "fmt"
    "io/fs"
    "path"
    "path/filepath"
    "runtime"
    "strings"
)

func main() {
    fmt.Println(runtime.Version(), runtime.GOOS, runtime.GOARCH)
    for _, v := range []string{"", ".", "..", "a/../b", "a/./b", "a//b", "a/b/", "/a", "C:foo", "a\\b", "NUL.txt", "a/../../b", "ä/😀"} {
        out, err := filepath.Localize(v)
        fmt.Printf("%q IsLocal=%t ValidPath=%t Localize=%q err=%v Clean=%q\n", v, filepath.IsLocal(v), fs.ValidPath(v), out, err, path.Clean(v))
    }
    for _, c := range [][2]string{{"/a/b","/a"},{"/ab","/a"},{"/a/./b","/a/b"},{"a/../b","a"},{"a/b","a"},{"a","."}} {
        r,e:=filepath.Rel(c[1],c[0])
        fmt.Printf("value=%q prefix=%q stringHasPrefix=%t Rel=%q err=%v\n",c[0],c[1],strings.HasPrefix(c[0],c[1]),r,e)
    }
}
