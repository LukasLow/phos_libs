// Standalone Go stdlib comparator, not a Legacy dependency.
package main

import (
	"fmt"
	"math"
	"slices"
	"strings"
)

func some(v int) string { return fmt.Sprintf("Some(%d)", v) }
func ends(xs []int) (string, string, bool) {
	if len(xs) == 0 {
		return "None", "None", true
	}
	return some(xs[0]), some(xs[len(xs)-1]), false
}
func inspect(xs []int) {
	a, b, c := ends(xs)
	fmt.Println(a, b, c)
	pieces := make([]string, len(xs))
	for i, v := range xs {
		pieces[i] = fmt.Sprint(v)
	}
	fmt.Println("[" + strings.Join(pieces, ", ") + "]")
}
func insert(xs *[]int, i int64, value int) string {
	if i < 0 || i > int64(len(*xs)) {
		return some(value)
	}
	*xs = slices.Insert(*xs, int(i), value)
	return "None"
}
func remove(xs *[]int, i int64) string {
	if i < 0 || i >= int64(len(*xs)) {
		return "None"
	}
	v := (*xs)[i]
	*xs = slices.Delete(*xs, int(i), int(i)+1)
	return some(v)
}
func pop(xs *[]int) string { return remove(xs, int64(len(*xs))-1) }
func main() {
	data := []int{}
	inspect(data)
	fmt.Println(pop(&data))
	fmt.Println(remove(&data, 0))
	fmt.Println(insert(&data, 1, 100))
	fmt.Println(insert(&data, -1, 101))
	fmt.Println(insert(&data, math.MinInt64, 102))
	fmt.Println(insert(&data, math.MaxInt64, 103))
	inspect(data)
	fmt.Println(insert(&data, 0, 7))
	fmt.Println(insert(&data, 0, 5))
	fmt.Println(insert(&data, 2, 7))
	fmt.Println(insert(&data, 1, 9))
	inspect(data)
	a, b, _ := ends(data[1:3])
	fmt.Println(a, b, len(data[1:1]) == 0)
	fmt.Println(remove(&data, math.MinInt64))
	fmt.Println(remove(&data, math.MaxInt64))
	fmt.Println(remove(&data, 4))
	fmt.Println(remove(&data, 1))
	inspect(data)
	fmt.Println(pop(&data))
	fmt.Println(remove(&data, 0))
	fmt.Println(pop(&data))
	fmt.Println(pop(&data))
	inspect(data)
	fmt.Println(insert(&data, 0, 12))
	fmt.Println(insert(&data, 1, 13))
	clear(data)
	data = data[:0]
	clear(data)
	data = data[:0]
	inspect(data)
	data = append(data, 42)
	inspect(data)
}
