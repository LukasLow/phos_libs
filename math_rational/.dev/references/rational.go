// Regenerate from this directory with go run rational.go > rational.txt
package main

import (
	"fmt"
	"math"
	"math/big"
)

func show(value *big.Rat) string {
	if !value.Num().IsInt64() || !value.Denom().IsInt64() {
		return "Overflow"
	}
	return value.String()
}

// Columns: a b c d, Float bits of a/b and its exact dyadic value, normalized
// a/b, comparison, sum, difference, product, quotient. Zero denominators
// are classified here since big.Rat rejects them with a panic.
func main() {
	const low, high = math.MinInt64, math.MaxInt64
	for _, pair := range [][4]int64{
		{12, -18, 5, 6}, {-3, -9, 2, 6}, {0, low, 0, 7}, {4, 3, 0, -2},
		{0, 1, -7, 9}, {1, 0, 3, 4}, {3, 4, 0, 0}, {0, 0, 0, 0},
		{9007199254740993, 9007199254740992, 1, 1}, {9007199254740995, 9007199254740992, 1, 1},
		{9007199254740993, 9007199254740994, 1, 1}, {1, 10, 1, 3}, {1, 1 << 62, 1, 2},
		{low, low, low, -high}, {low, low, low, high}, {low, high, -high, low}, {-high, low, high, high},
		{low, low, low, low}, {low, 1, low, 1}, {low, 1, -1, 1},
		{low, -1, 1, -1}, {1, low, 2, low}, {low, 2, 2, 1}, {low, -2, 3, 7},
		{high, 1, 1, 1}, {high, 2, high, 2}, {high, 2, 2, high},
		{high, high - 1, high - 1, high - 2}, {-high, high - 1, 1 - high, high - 2},
		{low, high, high, high - 1}, {low, high, low, high}, {1, high, 1, high - 1},
		{high - 1, high, high, high - 1}, {high, 3, high, -3}, {1, 6, 1, 3},
		{7540113804746346429, 4660046610375530309, 4660046610375530309, 2880067194370816120},
	} {
		a, b, c, d := pair[0], pair[1], pair[2], pair[3]
		fmt.Print(a, b, c, d, " ")
		if b != 0 {
			rounded, _ := big.NewRat(a, b).Float64()
			fmt.Print(math.Float64bits(rounded), " ", show(new(big.Rat).SetFloat64(rounded)), " ")
		} else {
			fmt.Print("0 0/1 ")
		}
		if b == 0 || d == 0 {
			lhs := "ZeroDenominator"
			if b != 0 {
				lhs = show(big.NewRat(a, b))
			}
			fmt.Println(lhs, "Err(ZeroDenominator) ZeroDenominator ZeroDenominator ZeroDenominator ZeroDenominator")
			continue
		}
		x, y := big.NewRat(a, b), big.NewRat(c, d)
		quotient := "ZeroDivisor"
		if y.Sign() != 0 {
			quotient = show(new(big.Rat).Quo(x, y))
		}
		fmt.Printf("%s Ok(%d) %s %s %s %s\n", show(x), x.Cmp(y), show(new(big.Rat).Add(x, y)),
			show(new(big.Rat).Sub(x, y)), show(new(big.Rat).Mul(x, y)), quotient)
	}
}
