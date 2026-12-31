// Independent Go comparison for data:list search, ordering and compaction.
package main

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"
)

func show(xs []int) string {
	strs := make([]string, len(xs))
	for i, v := range xs {
		strs[i] = strconv.Itoa(v)
	}
	return "[" + strings.Join(strs, ", ") + "]"
}
func some(v int) string { return fmt.Sprintf("Some(%d)", v) }
func index(i int) string {
	if i < 0 {
		return "None"
	}
	return some(i)
}
func last(xs []int, target int) int {
	for i := len(xs) - 1; i >= 0; i-- {
		if xs[i] == target {
			return i
		}
	}
	return -1
}
func extrema(xs []int) (string, string) {
	if len(xs) == 0 {
		return "None", "None"
	}
	return some(slices.Min(xs)), some(slices.Max(xs))
}
func inspect(xs []int) {
	fmt.Println(show(xs))
	lo, hi := extrema(xs)
	fmt.Println(slices.IsSorted(xs), lo, hi)
	targets := []int{-5, -1, 0, 1, 2, 4, 9}
	for _, target := range targets {
		fmt.Println(slices.Contains(xs, target), index(slices.Index(xs, target)), index(last(xs, target)))
	}
	slices.SortStableFunc(xs, func(a, b int) int {
		if a < b {
			return -1
		}
		if a > b {
			return 1
		}
		return 0
	})
	fmt.Println(show(xs))
	fmt.Println(slices.IsSorted(xs))
	for _, target := range targets {
		lo, found := slices.BinarySearch(xs, target)
		hi := sort.Search(len(xs), func(i int) bool { return xs[i] > target })
		match := "None"
		if found {
			match = some(lo)
		}
		fmt.Println(match, lo, hi)
	}
	xs = slices.Compact(xs)
	fmt.Println(show(xs))
	slices.Reverse(xs)
	fmt.Println(show(xs))
}
func main() {
	for _, xs := range [][]int{{}, {1}, {2, 2, 2}, {4, 0, 1, 4, -1, 1, 2}, {-1, 0, 1, 1, 2, 4}, {9, 4, 2, 1, 0, -1, -5}} {
		inspect(xs)
	}
	items := []int{99, -1, 1, 1, 4, -99}
	view := items[1:5]
	lo, found := slices.BinarySearch(view, 1)
	if !found {
		panic("fixture")
	}
	hi := sort.Search(len(view), func(i int) bool { return view[i] > 1 })
	fmt.Println(index(slices.Index(view, 1)), index(last(view, 1)), some(lo))
	fmt.Println(lo, hi)
	min, max := extrema(view)
	fmt.Println(min, max, slices.IsSorted(view))
	fmt.Println(slices.Contains(view, 99), show(items))
	fmt.Println(show(slices.Compact([]int{2, 2, 1, 2, 2})))
}
