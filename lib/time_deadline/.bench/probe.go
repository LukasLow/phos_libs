// Pure Go baseline with the same signed nanosecond domain and checked bounds.
package main

import (
	"fmt"
	"math"
	"os"
	"runtime"
	"strconv"
	"time"
)

type point struct {
	ns    time.Duration
	clock uint64
}

func (p point) after(d time.Duration) point {
	if d < 0 || p.ns > math.MaxInt64-d {
		panic("invalid timeout")
	}
	return point{p.ns + d, p.clock}
}

func (p point) expired(now point) bool {
	if p.clock != now.clock {
		panic("different clock")
	}
	return p.ns <= now.ns
}

func (p point) remaining(now point) time.Duration {
	if p.expired(now) {
		return 0
	}
	d := p.ns - now.ns
	if d < 0 {
		panic("overflow")
	}
	return d
}

func operation(name string) func(int64) int64 {
	now := point{0, 7}
	switch name {
	case "after":
		return func(x int64) int64 { return int64(point{time.Duration(x), 7}.after(17).ns) }
	case "expired":
		return func(x int64) int64 {
			p := point{time.Duration(x), 7}
			if p.expired(now) {
				return 1
			}
			return 0
		}
	case "remaining":
		return func(x int64) int64 { return int64(point{time.Duration(x), 7}.remaining(now)) }
	case "min":
		return func(x int64) int64 {
			p := point{time.Duration(x), 7}
			if p.expired(now) {
				return int64(p.ns)
			}
			return int64(now.ns)
		}
	case "wait_ms":
		return func(x int64) int64 {
			rest := point{time.Duration(x), 7}.remaining(now)
			ms := rest.Milliseconds()
			if rest%time.Millisecond != 0 {
				ms++
			}
			return ms
		}
	}
	panic("unknown operation")
}

func number(s string) int {
	n, err := strconv.Atoi(s)
	if err != nil {
		panic(err)
	}
	return n
}

func main() {
	op := operation(os.Args[1])
	values := make([]int64, number(os.Args[2]))
	for i := range values {
		values[i] = int64(i)*123457%4000001 - 2000000
	}
	reps := number(os.Args[3])
	var sum int64
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	start := time.Now()
	for i := 0; i < reps; i++ {
		for _, x := range values {
			sum += op(x)
		}
	}
	ns := time.Since(start).Nanoseconds()
	runtime.ReadMemStats(&after)
	fmt.Println(sum, ns, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
}
