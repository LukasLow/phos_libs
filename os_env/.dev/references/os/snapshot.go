// Optional Go baseline for sorted, independent Unicode snapshots.
package main

import (
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"unicode/utf8"
)

func main() {
	runs, err := strconv.Atoi(os.Args[1])
	if err != nil {
		panic(err)
	}
	var last []entry
	var value string
	var before, after runtime.MemStats
	total := 0
	count := os.Args[len(os.Args)-1] == "count"
	copyStrings := os.Args[3] == "copy"
	lookup := os.Args[2] != "snapshot"
	key := "K0000"
	if os.Args[2] == "late" {
		key = "END_KEY"
	}
	if count {
		runtime.ReadMemStats(&before)
	}
	if lookup {
		for i := 0; i < runs; i++ {
			found, ok := os.LookupEnv(key)
			if ok {
				if !utf8.ValidString(found) {
					panic("invalid value")
				}
				value = found
				if copyStrings {
					value = strings.Clone(found)
				}
				total++
			}
		}
	} else {
		for i := 0; i < runs; i++ {
			last = snapshot(copyStrings)
			total += len(last)
		}
	}
	if count {
		runtime.ReadMemStats(&after)
		fmt.Fprintln(os.Stderr, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
	}
	fmt.Println(total)
	if lookup {
		fmt.Println(value)
	}
	for _, item := range last {
		fmt.Println(item.name, item.value)
	}
}
