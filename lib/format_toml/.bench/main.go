package main

import (
	"fmt"
	"os"
	"runtime"
	"strconv"
	"time"
	"unicode/utf8"
)

var rows []entry
var problem failure

func number(s string) int {
	n, err := strconv.Atoi(s)
	if err != nil {
		panic(err)
	}
	return n
}

func report() {
	switch problem.kind {
	case "":
		fmt.Println(len(rows))
		for _, r := range rows {
			fmt.Printf("%d %d %d %s %s\n", r.at, r.value, r.line, r.key, r.raw)
		}
	case "InvalidLimits":
		fmt.Println(problem.kind)
	case "InputLimitExceeded":
		fmt.Printf("%s(%d)\n", problem.kind, problem.at)
	default:
		fmt.Printf("%s(%d, %d)\n", problem.kind, problem.at, problem.line)
	}
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil || !utf8.Valid(data) {
		panic("expected a readable UTF-8 file")
	}
	source := string(data)
	b, e, n := number(os.Args[2]), number(os.Args[3]), number(os.Args[4])
	rows, problem = parse(source, b, e)
	if n == 0 {
		report()
		return
	}
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	start := time.Now()
	for i := 0; i < n; i++ {
		rows, problem = parse(source, b, e)
	}
	ns := time.Since(start).Nanoseconds()
	runtime.ReadMemStats(&after)
	fmt.Println(ns, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
}
