// Optional reference for compare.py, using only the Go standard library.
package main

import (
	"bytes"
	"fmt"
	"math/bits"
	"os"
	"runtime"
	"strconv"
	"time"
	"unicode/utf8"
)

type result struct {
	hash                        uint64
	count, offset, line, column int
}

func (s *result) emit(begin, end int, code uint64) {
	s.hash = s.hash*1099511628211 ^ uint64(begin) ^ bits.RotateLeft64(uint64(end), 21) ^ bits.RotateLeft64(code, 42)
	s.count++
}

func (s *result) step(r rune, width int) {
	s.offset += width
	if r == '\n' {
		s.line++
		s.column = 1
	} else {
		s.column++
	}
}

func initial() result { return result{hash: 14695981039346656037, line: 1, column: 1} }

// Each decode sees only the current chunk and at most three retained bytes.
// A partial prefix is completed before looking at the rest of the chunk.
func chunks(data []byte, size int, lines bool) result {
	s := initial()
	var pending [4]byte
	n, begin := 0, 0
	cr := false
	for len(data) > 0 {
		limit := min(len(data), size)
		part := data[:limit]
		data = data[limit:]
		for len(part) > 0 {
			var r rune
			var w int
			if n > 0 {
				for len(part) > 0 && !utf8.FullRune(pending[:n]) {
					pending[n] = part[0]
					n++
					part = part[1:]
				}
				if !utf8.FullRune(pending[:n]) {
					break
				}
				r, w = utf8.DecodeRune(pending[:n])
				n = 0
			} else {
				if !utf8.FullRune(part) {
					n = copy(pending[:], part)
					break
				}
				r, w = utf8.DecodeRune(part)
				part = part[w:]
			}
			if r == utf8.RuneError && w == 1 {
				panic("malformed UTF-8")
			}
			if !lines {
				s.emit(s.offset, s.offset+w, uint64(r))
			} else if r == '\n' {
				if cr {
					s.emit(begin, s.offset-1, 2)
				} else {
					s.emit(begin, s.offset, 1)
				}
				begin = s.offset + w
			}
			cr = r == '\r'
			s.step(r, w)
		}
	}
	if n != 0 {
		panic("truncated UTF-8")
	}
	if lines && begin < s.offset {
		s.emit(begin, s.offset, 0)
	}
	return s
}

//go:noinline
func peek(data []byte) (rune, int) { return utf8.DecodeRune(data) }

func scan(data []byte, mode string) result {
	s := initial()
	begin := -1
	for s.offset < len(data) {
		part := data[s.offset:]
		r, w := peek(part)
		if mode == "tokens" {
			if r == ' ' || (r >= 9 && r <= 13) {
				if begin >= 0 {
					s.emit(begin, s.offset, 0)
					begin = -1
				}
			} else if begin < 0 {
				begin = s.offset
			}
		} else {
			if mode == "peek_next" {
				other, width := peek(part)
				if other != r || width != w {
					panic("peek mismatch")
				}
			}
			s.hash = s.hash*1099511628211 ^ uint64(r)
			s.count++
		}
		s.step(r, w)
	}
	if begin >= 0 {
		s.emit(begin, s.offset, 0)
	}
	return s
}

//go:noinline
func validate(data []byte, s result) {
	p := data[:s.offset]
	if s.line != 1+bytes.Count(p, []byte{'\n'}) || s.column != 1+utf8.RuneCount(p[bytes.LastIndexByte(p, '\n')+1:]) {
		panic("bad mark")
	}
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		panic(err)
	}
	size, err := strconv.Atoi(os.Args[2])
	if err != nil || size < 0 {
		panic("size")
	}
	if !utf8.Valid(data) {
		panic("invalid fixture")
	}
	end := scan(data, "next")
	modes := []string{"next", "peek_next", "tokens", "lines", "reset_16_end_and_start"}
	if size > 0 {
		modes = []string{"scalar", "lines"}
	}
	for _, mode := range modes {
		var before, after runtime.MemStats
		var s result
		runtime.ReadMemStats(&before)
		start := time.Now()
		switch mode {
		case "scalar", "lines":
			width := size
			if width == 0 {
				width = len(data)
			}
			s = chunks(data, width, mode == "lines")
		case "reset_16_end_and_start":
			for i := 0; i < 16; i++ {
				validate(data, initial())
				validate(data, end)
			}
			s = end
		default:
			s = scan(data, mode)
		}
		ns := time.Since(start).Nanoseconds()
		runtime.ReadMemStats(&after)
		fmt.Printf("%s,%d,%d,0,%d,%d,%d,%d,%d,%d\n", mode, ns, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, s.hash, s.count, s.offset, s.line, s.column)
	}
}
