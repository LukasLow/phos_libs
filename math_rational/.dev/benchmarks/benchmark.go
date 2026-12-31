// Run after building the Legacy benchmark. See README.md.
package main

import (
	"fmt"
	"math"
	"math/big"
	"os"
	"os/exec"
	"slices"
	"time"
)

func workload(mode int) int64 {
	var total int64
	if mode == 0 {
		return total
	}
	var left, right, plus, minus, product, quotient big.Rat
	for i := int64(0); i < 100000; i++ {
		if mode == 1 {
			left.SetFrac64(i%201-100, i%89+1)
			right.SetFrac64(i%97+1, i%53+1)
			plus.Add(&left, &right)
			minus.Sub(&left, &right)
			product.Mul(&left, &right)
			quotient.Quo(&left, &right)
			total += plus.Num().Int64() + minus.Denom().Int64() + product.Num().Int64() + quotient.Denom().Int64() + int64(left.Cmp(&right))
		} else {
			top := math.MaxInt64 - i
			left.SetFrac64(top, top-1)
			right.SetFrac64(top-1, top)
			product.Mul(&left, &right)
			quotient.Quo(&left, &left)
			total += product.Num().Int64() + quotient.Denom().Int64() + int64(left.Cmp(&right))
		}
	}
	return total
}

func main() {
	if len(os.Args) >= 2 && os.Args[1] == "--child" {
		fmt.Printf("Ok(%d)\n", workload(len(os.Args)-2))
		return
	}
	if len(os.Args) != 2 {
		panic("pass the built Legacy executable")
	}
	for mode, name := range []string{"empty", "mixed", "wide"} {
		args := []string{"a", "b"}[:mode]
		expected := fmt.Sprintf("Ok(%d)\n", workload(mode))
		var samples [2][]time.Duration
		for round := 0; round <= 7; round++ {
			for step := 0; step < 2; step++ {
				which := (step + round) % 2
				cmd := exec.Command(os.Args[1], args...)
				if which == 1 {
					cmd = exec.Command(os.Args[0], append([]string{"--child"}, args...)...)
				}
				start := time.Now()
				out, err := cmd.Output()
				elapsed := time.Since(start)
				if err != nil || string(out) != expected {
					panic(fmt.Sprintf("%v: %q, want %q", err, out, expected))
				}
				if round > 0 {
					samples[which] = append(samples[which], elapsed)
				}
			}
		}
		fmt.Print(name, " ", expected)
		for i, lang := range []string{"legacy", "go"} {
			slices.Sort(samples[i])
			fmt.Println(lang, samples[i])
		}
	}
}
