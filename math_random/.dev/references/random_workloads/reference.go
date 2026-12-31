// Standalone ordinary simulation oracle; not Go's math/rand implementation.
// SplitMix64 arithmetic uses Go's wrapping uint64 semantics.
package main

import (
	"fmt"
	"math"
	"os"
)

const mask = 1000000007

func next(state *uint64) uint64 {
	*state += 0x9e3779b97f4a7c15
	z := *state
	z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9
	z = (z ^ (z >> 27)) * 0x94d049bb133111eb
	return z ^ (z >> 31)
}

func below(state *uint64, bound uint64) uint64 {
	threshold := -bound % bound
	for {
		value := next(state)
		if value >= threshold {
			return value % bound
		}
	}
}

func fold(digest, value int64) int64 {
	return (digest*131 + value) % mask
}

func midpoint(word uint64) float64 {
	return float64((word>>12)*2+1) / (1 << 53)
}

func main() {
	if len(os.Args) != 2 {
		panic("expected one named workload")
	}
	state := uint64(42)
	digest := int64(0)
	values := [8]int64{0, 1, 2, 3, 4, 5, 6, 7}
	switch os.Args[1] {
	case "raw":
		var checksum uint64
		for i := 0; i < 1_000_000; i++ {
			checksum ^= next(&state)
		}
		fmt.Println(checksum, state)
		return
	case "range":
		for i := 0; i < 200_000; i++ {
			digest = fold(digest, int64(7+below(&state, 97)))
		}
	case "choice":
		for i := 0; i < 20_000; i++ {
			digest = fold(digest, int64(below(&state, uint64(len(values)))))
		}
	case "shuffle":
		for i := 0; i < 2_000; i++ {
			for n := len(values); n > 1; n-- {
				chosen := int(below(&state, uint64(n)))
				values[n-1], values[chosen] = values[chosen], values[n-1]
			}
			for _, value := range values {
				digest = fold(digest, value)
			}
		}
	case "sample":
		for i := 0; i < 2_000; i++ {
			// Equivalent draw sequence, explicit swap-tail reference pool.
			pool := values
			for draw := 0; draw < 4; draw++ {
				size := len(pool) - draw
				chosen := int(below(&state, uint64(size)))
				digest = fold(digest, pool[chosen])
				pool[chosen] = pool[size-1]
			}
		}
	case "weighted":
		weights := [8]uint64{0, 1, 3, 7, 0, 9, 2, 4}
		for i := 0; i < 20_000; i++ {
			total := uint64(0)
			for _, weight := range weights {
				total += weight
			}
			ticket := below(&state, total)
			for index, weight := range weights {
				if ticket < weight {
					digest = fold(digest, int64(index))
					break
				}
				ticket -= weight
			}
		}
	case "weighted_distinct":
		weights := [8]uint64{0, 1, 3, 7, 0, 9, 2, 4}
		for i := 0; i < 2_000; i++ {
			remaining := weights
			total := uint64(0)
			for _, weight := range remaining {
				total += weight
			}
			for draw := 0; draw < 4; draw++ {
				ticket := below(&state, total)
				for index, weight := range remaining {
					if ticket < weight {
						digest = fold(digest, int64(index))
						remaining[index] = 0
						total -= weight
						break
					}
					ticket -= weight
				}
			}
		}
	case "normal":
		var first, second float64
		for i := 0; i < 2_000; i++ {
			radial := midpoint(next(&state))
			angular := midpoint(next(&state))
			radius := math.Sqrt(-2 * math.Log(radial))
			theta := (2 * math.Pi) * angular
			first += 10 + 2*(radius*math.Cos(theta))
			second += 10 + 2*(radius*math.Sin(theta))
		}
		fmt.Printf("%.17g %.17g %d\n", first, second, state)
		return
	default:
		panic("unknown workload")
	}
	fmt.Println(digest, state)
}
