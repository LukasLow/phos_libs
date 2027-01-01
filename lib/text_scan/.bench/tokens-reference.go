package main

import (
	"fmt"
	"math/bits"
	"strings"
	"unicode/utf8"
)

func hashSpan(hash uint64, begin, end int, ending uint64) uint64 {
	return hash*1099511628211 ^ uint64(begin) ^ bits.RotateLeft64(uint64(end), 21) ^ bits.RotateLeft64(ending, 42)
}

func main() {
	for _, fixture := range []struct{ name, pattern string }{{"ascii", "abc\r\n\tz\n"}, {"unicode", "aé中😀e\u0301\r\n\t"}} {
		source := strings.Repeat(fixture.pattern, 1048576/len(fixture.pattern))
		for _, mode := range []string{"tokens", "lines"} {
			hash, count := uint64(14695981039346656037), 0
			if mode == "tokens" {
				begin := -1
				for offset, r := range source {
					space := r == ' ' || (r >= 9 && r <= 13)
					if space && begin >= 0 {
						hash = hashSpan(hash, begin, offset, 0)
						count++
						begin = -1
					}
					if !space && begin < 0 {
						begin = offset
					}
				}
				if begin >= 0 {
					hash = hashSpan(hash, begin, len(source), 0)
					count++
				}
			} else {
				begin := 0
				for _, segment := range strings.SplitAfter(source, "\n") {
					if segment == "" {
						continue
					}
					ending, content := uint64(0), segment
					if strings.HasSuffix(segment, "\r\n") {
						ending = 2
						content = segment[:len(segment)-2]
					} else if strings.HasSuffix(segment, "\n") {
						ending = 1
						content = segment[:len(segment)-1]
					}
					hash = hashSpan(hash, begin, begin+len(content), ending)
					count++
					begin += len(segment)
				}
			}
			line := 1 + strings.Count(source, "\n")
			column := 1 + utf8.RuneCountInString(source[strings.LastIndex(source, "\n")+1:])
			fmt.Printf("%s,%s,%d,%d,%d,%d,%d\n", fixture.name, mode, hash, count, len(source), line, column)
		}
	}
}
