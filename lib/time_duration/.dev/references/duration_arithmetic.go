// Independent Go comparison for representable signed duration operations.
// Go wraps raw overflowing arithmetic and saturates Round/Abs at its limits;
// Legacy checks those cases separately against an exact wide integer oracle.
package main

import (
	"fmt"
	"time"
)

func main() {
	for _, pair := range [][2]int64{{-15, 10}, {-14, 10}, {-5, 2}, {15, 10}, {14, 10}, {5, 2}, {-1, 3}, {1, 3}, {0, 3}, {-1000000001, 1000}, {1000000001, 1000}, {-7, -3}, {7, -3}} {
		lhs, rhs := time.Duration(pair[0]), time.Duration(pair[1])
		fmt.Println(int64(lhs + rhs))
		fmt.Println(int64(lhs - rhs))
		fmt.Println(int64(lhs * rhs))
		fmt.Println(int64(lhs / rhs))
		fmt.Println(int64(lhs.Abs()))
		fmt.Println(int64(-lhs))
		fmt.Println(int64(lhs % rhs))
		if rhs > 0 {
			fmt.Println(int64(lhs.Truncate(rhs)))
			fmt.Println(int64(lhs.Round(rhs)))
		}
	}
}
