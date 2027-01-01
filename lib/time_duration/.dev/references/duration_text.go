// Independent Go parser reference for the shared, exact-nanosecond grammar.
package main

import (
	"fmt"
	"time"
)

func main() {
	for _, text := range []string{
		"0", "+0", "-0", "0s", ".5s", "1.s",
		"+1h2m3.004s", "-1h2m3.004s", "3s2m1h", "24h",
		"1ns1us1ms1s1m1h", "1µs", "1μs",
		"9223372036854775807ns", "-9223372036854775808ns",
		"9223372036.854775807s", "-9223372036.854775808s",
		"2562047h47m16.854775807s", "-2562047h47m16.854775808s",
		"0.000000000005h", "0.0000000001m", "1.000000000000000000ns",
	} {
		parsed, err := time.ParseDuration(text)
		if err != nil {
			panic(err)
		}
		fmt.Println(int64(parsed))
	}
}
