package main

import (
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

type Cursor struct {
	source            string
	offset, line, col int
}
type Result struct {
	hash                     uint64
	count, offset, line, col int
}

//go:noinline
func cursor(s string) Cursor { return Cursor{source: s, line: 1, col: 1} }
func (c *Cursor) peek() (rune, int) {
	if c.offset == len(c.source) {
		return 0, 0
	}
	return utf8.DecodeRuneInString(c.source[c.offset:])
}
func (c *Cursor) read() (rune, int) {
	p, w := c.peek()
	if w == 0 {
		return p, w
	}
	c.offset += w
	if p == '\n' {
		c.line++
		c.col = 1
	} else {
		c.col++
	}
	return p, w
}
func traverse(c *Cursor, peek bool) Result {
	h := uint64(14695981039346656037)
	n := 0
	for {
		var seen rune
		var sw int
		if peek {
			seen, sw = c.peek()
		}
		p, w := c.read()
		if peek && (p != seen || w != sw) {
			panic("peek mismatch")
		}
		if w == 0 {
			break
		}
		h = h*1099511628211 ^ uint64(p)
		n++
	}
	return Result{h, n, c.offset, c.line, c.col}
}
func reference(s string) Result {
	h := uint64(14695981039346656037)
	n, l, c := 0, 1, 1
	for _, p := range s {
		h = h*1099511628211 ^ uint64(p)
		n++
		if p == '\n' {
			l++
			c = 1
		} else {
			c++
		}
	}
	return Result{h, n, len(s), l, c}
}

var cursorSink Cursor

func main() {
	mode := os.Args[1]
	raw, err := os.ReadFile(os.Args[2])
	if err != nil {
		panic(err)
	}
	s := string(raw)
	if !utf8.ValidString(s) {
		panic("invalid fixture")
	}
	raw = nil
	reps, err := strconv.ParseUint(os.Args[3], 10, 64)
	if err != nil {
		panic(err)
	}
	expected := reference(s)
	w := cursor(s)
	if traverse(&w, true) != expected {
		panic("mismatch")
	}
	runtime.GC()
	var before, after runtime.MemStats
	var elapsed time.Duration
	var allocs, bytes uint64
	if mode == "init" {
		runtime.ReadMemStats(&before)
		start := time.Now()
		for i := uint64(0); i < reps; i++ {
			cursorSink = cursor(s)
		}
		elapsed = time.Since(start)
		runtime.ReadMemStats(&after)
		allocs = after.Mallocs - before.Mallocs
		bytes = after.TotalAlloc - before.TotalAlloc
	} else {
		runtime.ReadMemStats(&before)
		for i := uint64(0); i < reps; i++ {
			state := cursor(s)
			start := time.Now()
			got := traverse(&state, mode == "peekread")
			elapsed += time.Since(start)
			if got != expected {
				panic("mismatch")
			}
		}
		runtime.ReadMemStats(&after)
		allocs = after.Mallocs - before.Mallocs
		bytes = after.TotalAlloc - before.TotalAlloc
	}
	var hwm uint64
	status, _ := os.ReadFile("/proc/self/status")
	for _, line := range strings.Split(string(status), "\n") {
		if strings.HasPrefix(line, "VmHWM:") {
			f := strings.Fields(line)
			if len(f) > 1 {
				hwm, _ = strconv.ParseUint(f[1], 10, 64)
			}
		}
	}
	fmt.Printf("%d\t%d\t%d\t-1\t%d\t%d\t%d\t%d\t%d\t%d\t%d\t0\t-1\t-1\t-1\t-1\n", reps, elapsed.Nanoseconds(), allocs, bytes, hwm, expected.hash, expected.count, expected.offset, expected.line, expected.col)
}
