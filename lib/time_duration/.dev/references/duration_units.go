// Independent Go comparison for signed integer unit quotients and rounding.
// go run duration_units.go
package main

import (
	"fmt"
	"time"
)

func main() {
	for _, unit := range []time.Duration{time.Nanosecond, time.Microsecond, time.Millisecond, time.Second, time.Minute, time.Hour, 24 * time.Hour} {
		// Keep Round results representable: Go saturates otherwise.
		for _, ns := range []time.Duration{-unit - unit/2, -unit / 2, -1, 0, 1, unit / 2, unit + unit/2} {
			fmt.Println(int64(ns / unit))
			fmt.Println(int64(ns % unit))
			fmt.Println(int64(ns.Round(unit) / unit))
		}
	}
}
