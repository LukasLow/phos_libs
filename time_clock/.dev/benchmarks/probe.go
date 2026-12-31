package main

import (
	"fmt"
	"runtime"
	"time"
)

func run(name string, values []int64, op func(int64) int64) {
	for _, size := range []int{0, 256, len(values)} {
		reps := 1
		if size == 256 {
			reps = 1024
		}
		var sum int64
		var before, after runtime.MemStats
		runtime.ReadMemStats(&before)
		start := time.Now()
		for i := 0; i < reps; i++ {
			for _, sec := range values[:size] {
				sum += op(sec)
			}
		}
		ns := time.Since(start).Nanoseconds()
		runtime.ReadMemStats(&after)
		fmt.Printf("%s,%d,%d,%d,%d,%d\n", name, size, ns, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, sum)
	}
}
func main() {
	values := make([]int64, 262144)
	for i := range values {
		values[i] = (int64(i)*123457)%3155760000 - 1577880000
	}
	origin := time.Now()
	run("mono", values, func(_ int64) int64 {
		if time.Since(origin) >= 0 {
			return 1
		}
		return 0
	})
	run("civil", values, func(sec int64) int64 {
		x := time.Unix(sec, 0).UTC()
		y, m, d := x.Date()
		h, min, s := x.Clock()
		return int64(y + int(m) + d + h + min + s)
	})
	berlin, err := time.LoadLocation("Europe/Berlin")
	if err != nil {
		panic(err)
	}
	run("offset", values, func(sec int64) int64 { _, offset := time.Unix(sec, 0).In(berlin).Zone(); return int64(offset) })
	texts := []string{"1969-12-31T23:59:59.999999999Z", "2024-10-27T02:30:00+02:00", "2024-10-27T06:15:00.123+05:45", "2000-02-29T00:00:00Z"}
	run("text", values, func(sec int64) int64 {
		input := texts[sec&3]
		stamp, err := time.Parse(time.RFC3339Nano, input)
		if err != nil {
			panic(err)
		}
		result := stamp.Format(time.RFC3339Nano)
		if result != input {
			panic(result)
		}
		return int64(len(result))
	})
}
