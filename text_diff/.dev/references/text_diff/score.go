// Optional independent benchmark. Only score is needed, so keep one
// in-place Myers frontier, with no edit history or per-token allocations.
package main

import (
	"fmt"
	"os"
)

func similarity(a, b []int) float64 {
	total := len(a) + len(b)
	if total == 0 {
		return 1
	}
	for len(a) > 0 && len(b) > 0 && a[0] == b[0] {
		a, b = a[1:], b[1:]
	}
	for len(a) > 0 && len(b) > 0 && a[len(a)-1] == b[len(b)-1] {
		a, b = a[:len(a)-1], b[:len(b)-1]
	}
	if len(a) == 0 || len(b) == 0 {
		return float64(total-len(a)-len(b)) / float64(total)
	}
	maxD := min(1024, len(a)+len(b))
	center := maxD + 1
	v := make([]int, 2*maxD+3)
	for d := 1; d <= maxD; d++ {
		for k := -d; k <= d; k += 2 {
			i := center + k
			x := v[i-1] + 1
			if k == -d || k < d && v[i-1] < v[i+1] {
				x = v[i+1]
			}
			y := x - k
			for x < len(a) && y < len(b) && a[x] == b[y] {
				x++
				y++
			}
			if x == len(a) && y == len(b) {
				return float64(total-d) / float64(total)
			}
			v[i] = x
		}
	}
	panic("distance limit")
}

func measure(size, stride, runs int) {
	var before, after []int
	for pos := 0; pos < size; pos++ {
		value := pos % 7
		before = append(before, value)
		if pos%stride == stride/2 {
			value = -1
		}
		after = append(after, value)
	}
	total := 0.0
	for range runs {
		total += similarity(before, after)
	}
	fmt.Println(total)
}

func main() {
	switch os.Args[1] {
	case "empty":
		measure(0, 1, 2000000)
	case "typical":
		measure(1000, 100, 10000)
	case "large":
		measure(100000, 100000, 500)
	case "disjoint":
		measure(128, 1, 200)
	}
}
