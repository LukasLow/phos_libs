// Optional positive-token scanner baseline; json.Valid validates arbitrary
// complete JSON documents, not the same public token/offset API.
package main

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"
	"time"
)

func main() {
	fmt.Println("bytes,iterations,ns_per_call,allocations_per_run")
	for _, c := range [][2]int{{1, 100000}, {32, 50000}, {8192, 2000}} {
		token := []byte(strings.Repeat("9", c[0]))
		check := func() {
			if !json.Valid(token) {
				panic("valid token rejected")
			}
		}
		for i := 0; i < 3; i++ {
			check()
		}
		a := testing.AllocsPerRun(100, check)
		start := time.Now()
		for i := 0; i < c[1]; i++ {
			check()
		}
		fmt.Printf("%d,%d,%.2f,%.0f\n", c[0], c[1], float64(time.Since(start).Nanoseconds())/float64(c[1]), a)
	}
}
