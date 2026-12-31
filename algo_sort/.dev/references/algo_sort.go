// Regenerate algo_sort.expected with Go's standard library.
package main

import (
	"cmp"
	"fmt"
	"slices"
	"strconv"
	"strings"
)

func show(xs []int64) string {
	parts := make([]string, len(xs))
	for i, x := range xs {
		parts[i] = strconv.FormatInt(x, 10)
	}
	return "[" + strings.Join(parts, ", ") + "]"
}

// Independent reference: sample in zero-based space, then apply
// Fisher-Yates choices to an index vector before gathering the result.
func shuffled(xs []int64, seed int64) ([]int64, int64) {
	indices := make([]int, len(xs))
	for i := range indices {
		indices[i] = i
	}
	for i := len(xs) - 1; i > 0; i-- {
		width := int64(i + 1)
		buckets := int64(2147483646) / width
		for {
			seed = 48271 * seed % 2147483647
			if (seed-1)/width < buckets {
				j := (seed - 1) % width
				indices[i], indices[j] = indices[j], indices[i]
				break
			}
		}
	}
	result := make([]int64, len(xs))
	for i, idx := range indices {
		result[i] = xs[idx]
	}
	return result, seed
}

func check(xs []int64) {
	desc := func(a, b int64) int { return cmp.Compare(b, a) }
	fmt.Println(slices.IsSorted(xs), slices.IsSortedFunc(xs, desc))
	sorted := slices.Clone(xs)
	slices.Sort(sorted)
	for range 5 {
		fmt.Println(show(sorted))
	}
	rev := slices.Clone(xs)
	slices.SortFunc(rev, desc)
	fmt.Println(show(rev), slices.IsSortedFunc(rev, desc))
	records := slices.Clone(xs)
	digit := func(a, b int64) int { return cmp.Compare(a%10, b%10) }
	slices.SortStableFunc(records, digit)
	fmt.Println(show(records))
	fmt.Println(show(records))
	slices.SortFunc(records, digit)
	fmt.Println(slices.IsSortedFunc(records, digit))
	slices.Sort(records)
	fmt.Println(show(records), slices.IsSorted(records))
	mixed, state := shuffled(xs, 42)
	fmt.Println(show(mixed), state)
	slices.Sort(mixed)
	fmt.Println(show(mixed))
}

func main() {
	for _, xs := range [][]int64{
		{}, {7}, {-1, 0, 3, 5, 5, 12}, {5, 4, 3, 2, 1, 0, -1}, {8, 8, 8, 8},
		{41, 12, 31, 22, 32, 11, 40, 20, 12, 11, 0, 99, -10, 90, 62, 12, 41},
		{9223372036854775807, -9223372036854775807, 0, 1},
	} {
		check(xs)
	}
	data := []int64{99, 2, 3, 4, 0}
	fmt.Println(slices.IsSorted(data[1:4]), slices.IsSortedFunc(data[1:4], func(a, b int64) int { return cmp.Compare(b, a) }))
	for range 3 {
		fmt.Println(-1, show(data))
	}
	// First draw hits the rejected upper bucket at width five.
	mixed, state := shuffled(data, 247665088)
	fmt.Println(state, show(mixed))
	mixed, state = shuffled(mixed, 2147483646)
	fmt.Println(state, show(mixed))
}
