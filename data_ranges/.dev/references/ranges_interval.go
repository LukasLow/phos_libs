package main

import (
	"math"
	"os"
)

type interval struct{ first, last int64 }

func (r interval) offset(x int64) (uint64, bool) {
	if x < r.first || x > r.last {
		return 0, false
	}
	return uint64(x) - uint64(r.first), true
}

func (r interval) intersect(s interval) (interval, bool) {
	result := interval{max(r.first, s.first), min(r.last, s.last)}
	return result, result.first <= result.last
}

func (r *interval) next() (int64, bool) {
	x := r.first
	if x > r.last {
		return 0, false
	}
	if x == r.last {
		*r = interval{1, 0}
	} else {
		r.first++
	}
	return x, true
}

func main() {
	switch len(os.Args) - 1 {
	case 0:
		workload(interval{0, -1})
	case 1:
		workload(interval{-16, 15})
	default:
		workload(interval{math.MinInt64, math.MaxInt64})
	}
}
