// Independent Go comparison for the shared, ordinary-relative fixture domain.
package main

import (
	"bufio"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"
)

type result struct {
	parts  []string
	flag   bool
	offset int
}

var sink result

func owned(s string) result {
	if s == "" || s == "." {
		return result{}
	}
	parts := strings.Split(s, "/")
	for i, p := range parts {
		parts[i] = strings.Clone(p)
	}
	return result{parts: parts}
}

// Fast exact prefix plus a component-wise fallback for repeated separators.
// As in the corpus, both arguments are relative and nonempty.
func strip(a, b string) (string, bool) {
	if rest, ok := strings.CutPrefix(a, b); ok {
		if rest != "" && rest[0] != '/' && b[len(b)-1] != '/' {
			return "", false
		}
		return strings.TrimLeft(rest, "/"), true
	}
	for b != "" {
		left, tail, _ := strings.Cut(a, "/")
		right, prefix, _ := strings.Cut(b, "/")
		if left != right {
			return "", false
		}
		a = strings.TrimLeft(tail, "/")
		b = strings.TrimLeft(prefix, "/")
	}
	return a, true
}

func apply(op, a, b string) result {
	if i := strings.IndexByte(a, 0); i >= 0 {
		return result{offset: i}
	}
	if strings.IndexByte(b, 0) >= 0 {
		panic("unexpected NUL")
	}
	switch op {
	case "normalize":
		return owned(filepath.Clean(a))
	case "join":
		return owned(filepath.Join(a, b))
	case "relative":
		rel, err := filepath.Rel(b, a)
		if err != nil {
			panic(err)
		}
		return owned(rel)
	case "prefix", "strip":
		rest, ok := strip(a, b)
		if op == "prefix" {
			return result{flag: ok}
		}
		if !ok {
			panic("mismatch")
		}
		return owned(rest)
	case "windows":
		normalized := strings.ReplaceAll(a, "\\", "/")
		if !filepath.IsLocal(normalized) {
			panic("non-local")
		}
		return owned(normalized)
	}
	panic("unknown operation")
}

func main() {
	rows := bufio.NewScanner(os.Stdin)
	rows.Buffer(nil, 1<<22)
	for rows.Scan() {
		fields := strings.Split(rows.Text(), "\t")
		op, a, b, want := fields[0], fields[1], fields[2], fields[3]
		n, err := strconv.Atoi(fields[4])
		if err != nil {
			panic(err)
		}
		sink = apply(op, a, b)
		got := strings.Join(sink.parts, "/")
		if op == "prefix" {
			got = strconv.FormatBool(sink.flag)
		}
		if op == "invalid" {
			got = strconv.Itoa(sink.offset)
		}
		if got != want {
			panic(op + ": " + got + " != " + want)
		}
		runtime.GC()
		var before, after runtime.MemStats
		runtime.ReadMemStats(&before)
		begin := time.Now()
		for i := 0; i < n; i++ {
			sink = apply(op, a, b)
		}
		ns := time.Since(begin).Nanoseconds() / int64(n)
		runtime.ReadMemStats(&after)
		fmt.Printf("%d,%d,%d\n", ns, (after.Mallocs-before.Mallocs)/uint64(n), (after.TotalAlloc-before.TotalAlloc)/uint64(n))
	}
	if rows.Err() != nil {
		panic(rows.Err())
	}
}
