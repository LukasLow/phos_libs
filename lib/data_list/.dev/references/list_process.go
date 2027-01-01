// Independent Go comparison for eager list processing and checked output bounds.
package main

import (
	"bytes"
	"fmt"
	"math"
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
func showNested(xs [][]int) string {
	strs := make([]string, len(xs))
	for i, v := range xs {
		strs[i] = show(v)
	}
	return "[" + strings.Join(strs, ", ") + "]"
}
func ok(s string) string  { return "Ok(" + s + ")" }
func err(s string) string { return "Err(" + s + ")" }
func inspect(xs []int) {
	mapped := make([]int, 0, len(xs))
	acc, count := 10, 0
	for _, v := range xs {
		mapped = append(mapped, 2*v)
		acc -= v
		if v > 0 {
			count++
		}
	}
	fmt.Println(show(mapped))
	fmt.Println(acc)
	fmt.Println(count > 0, count == len(xs), count)
	fmt.Println(show(xs))
}
func split(xs []int) ([]int, []int) {
	var yes, no []int
	for _, v := range xs {
		if v > 0 {
			yes = append(yes, v)
		} else {
			no = append(no, v)
		}
	}
	return yes, no
}
func zip(xs []int, ys []string) string {
	items := []string{}
	for i := 0; i < min(len(xs), len(ys)); i++ {
		items = append(items, fmt.Sprintf("Pair { left: %d, right: %q }", xs[i], ys[i]))
	}
	return "[" + strings.Join(items, ", ") + "]"
}
func chunk(xs []int, size int64) string {
	if size <= 0 {
		return err("InvalidSize")
	}
	var out [][]int
	for len(xs) > 0 {
		n := int64(len(xs))
		if size < n {
			n = size
		}
		out = append(out, xs[:n])
		xs = xs[n:]
	}
	return ok(showNested(out))
}
func windows(xs []int, size, limit int64) string {
	if size <= 0 {
		return err("InvalidSize")
	}
	if limit < 0 {
		return err("InvalidLimit")
	}
	if size > int64(len(xs)) {
		return ok("[]")
	}
	n := int64(len(xs)) - size + 1
	if n > limit/size {
		return err("OutputLimit")
	}
	var out [][]int
	for i := int64(0); i < n; i++ {
		out = append(out, xs[i:i+size])
	}
	return ok(showNested(out))
}
func flatten(xs [][]int) []int {
	var out []int
	for _, p := range xs {
		out = append(out, p...)
	}
	return out
}
func join(xs [][]int, sep []int, limit int64) string {
	if limit < 0 {
		return err("InvalidLimit")
	}
	var out []int
	for i, part := range xs {
		if i > 0 {
			out = append(out, sep...)
		}
		out = append(out, part...)
	}
	if int64(len(out)) > limit {
		return err("OutputLimit")
	}
	return ok(show(out))
}
func main() {
	inspect(nil)
	inspect([]int{1, 0, 2, -1, 2})
	inspect([]int{1, 2, 3})
	inspect([]int{-2, 0, -1})
	fmt.Println("[2, 4]", 2)
	yes, no := split([]int{1, 0, 2, -1, 2})
	fmt.Println(show(yes))
	fmt.Println("[]")
	fmt.Println(show(yes), show(no))
	fmt.Println("[] []")
	fmt.Println(zip([]int{1, 2, 3}, []string{"a", "b"}))
	fmt.Println(zip([]int{1}, []string{"a", "b", "c"}))
	fmt.Println(zip(nil, nil))
	fmt.Println(chunk([]int{1, 2, 3, 4, 5}, 2))
	fmt.Println(chunk([]int{1, 2}, math.MaxInt64))
	fmt.Println(chunk(nil, 2))
	fmt.Println(chunk(nil, 0))
	fmt.Println(chunk([]int{1}, math.MinInt64))
	fmt.Println(windows([]int{1, 2, 3}, 2, 4))
	fmt.Println(windows([]int{1, 2, 3}, 2, 3))
	fmt.Println(windows([]int{1, 2, 3}, 1, 3))
	fmt.Println(windows([]int{1, 2, 3}, math.MaxInt64, 0))
	fmt.Println(windows(nil, 1, 0))
	fmt.Println(windows(nil, 0, 0))
	fmt.Println(windows(nil, 1, -1))
	fmt.Println(windows([]int{1}, 1, math.MinInt64))
	fmt.Println(show(flatten([][]int{{1, 2}, {}, {3}})))
	fmt.Println(show(flatten(nil)))
	fmt.Println(join([][]int{{1}, {}, {2, 3}}, []int{0}, 5))
	fmt.Println(join([][]int{{1}, {}, {2, 3}}, []int{0}, 4))
	fmt.Println(join([][]int{{1}, {}, {2}}, nil, 2))
	fmt.Println(join([][]int{{}, {}, {}}, []int{0, 7}, 4))
	fmt.Println(join(nil, []int{0}, 0))
	fmt.Println(join(nil, []int{0}, -1))
	fmt.Println(strings.Join([]string{"a", "", "b"}, "-"))
	fmt.Println(strings.Join([]string{"a", "", "b"}, "-"))
	b := bytes.Join([][]byte{{65}, {}, {66}}, []byte{45})
	ints := make([]int, len(b))
	for i, v := range b {
		ints[i] = int(v)
	}
	fmt.Println(show(ints))
}
