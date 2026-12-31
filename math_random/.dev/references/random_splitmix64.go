// Standalone Go oracle for SplitMix64 (not a Legacy build dependency).
// Algorithm: Sebastiano Vigna's public-domain fixed-increment reference,
// https://prng.di.unimi.it/splitmix.c . Go uint64 operations wrap modulo 2^64.
package main

import (
	"fmt"
	"os"
)

const increment uint64 = 0x9e3779b97f4a7c15
const steps = 10_000_000

func next(state *uint64) uint64 {
	*state += increment
	z := *state
	z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9
	z = (z ^ (z >> 27)) * 0x94d049bb133111eb
	return z ^ (z >> 31)
}

func main() {
	if len(os.Args) != 2 {
		panic("expected vectors or bench")
	}
	switch os.Args[1] {
	case "vectors":
		for _, seed := range []uint64{0, ^uint64(0), ^increment + 1} {
			state := seed
			for i := 1; i <= 5; i++ {
				value := next(&state)
				fmt.Printf("%016x,%d,%016x,%016x\n", seed, i, state, value)
			}
		}
	case "bench":
		var state, checksum uint64
		for i := 0; i < steps; i++ {
			checksum ^= next(&state)
		}
		fmt.Println(checksum, state)
	default:
		panic("expected vectors or bench")
	}
}
