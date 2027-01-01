// Go reference for queries on the same synthetic snapshot as reads.hl.
package main

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

func find(entries []entry, key string) int {
	pos, ok := slices.BinarySearchFunc(entries, key, func(e entry, target string) int { return strings.Compare(e.name, target) })
	if ok {
		return pos
	}
	return -1
}

func query(entries []entry, keys []string) int {
	total := 0
	for _, key := range keys {
		if pos := find(entries, key); pos >= 0 {
			total += len(entries[pos].value) + 1
		}
	}
	return total
}

func main() {
	mode := os.Args[1]
	runs, err := strconv.Atoi(os.Args[2])
	if err != nil {
		panic(err)
	}
	count := os.Args[3] == "count"
	keys := os.Args[4:]
	var entries []entry
	if mode == "sorted" {
		entries = snapshot(false)
	}
	total := 0
	var before, after runtime.MemStats
	if count {
		runtime.ReadMemStats(&before)
	}
	begin := time.Now()
	for i := 0; i < runs; i++ {
		switch mode {
		case "build":
			total += len(snapshot(false))
		case "direct":
			for _, key := range keys {
				if value, ok := os.LookupEnv(key); ok {
					if !utf8.ValidString(value) {
						panic("invalid synthetic value")
					}
					total += len(value) + 1
				}
			}
		case "fresh":
			total += query(snapshot(false), keys)
		case "sorted":
			total += query(entries, keys)
		default:
			panic("unknown mode")
		}
	}
	elapsed := time.Since(begin).Nanoseconds()
	if count {
		runtime.ReadMemStats(&after)
		fmt.Fprintln(os.Stderr, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
	}
	fmt.Println(total, elapsed)
}
