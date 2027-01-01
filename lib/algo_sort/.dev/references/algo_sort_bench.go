// Separate benchmark baseline, using the same inputs and binary result stream.
package main

import (
	"bufio"
	"cmp"
	"encoding/binary"
	"fmt"
	"os"
	"runtime"
	"runtime/debug"
	"slices"
	"time"
)

func projection(layout string, n int) func(int64) int64 {
	switch layout {
	case "below", "at", "late", "middle", "early", "cycle", "double":
		k := int64(1)
		for width := n; width >= 4; width /= 4 {
			k *= 2
		}
		switch layout {
		case "below":
			return func(i int64) int64 { return i % (k - 1) }
		case "late":
			return func(i int64) int64 {
				if i == 0 {
					return k
				}
				return i % k
			}
		case "middle":
			return func(i int64) int64 {
				if i == int64(n/2) {
					return -1
				}
				return i % k
			}
		case "early":
			return func(i int64) int64 {
				if i == int64(n-1) {
					return k
				}
				return i % k
			}
		case "cycle":
			return func(i int64) int64 { return i % (k + 1) }
		case "double":
			return func(i int64) int64 { return (i * 40503 % 65537) % (2 * k) }
		}
		return func(i int64) int64 { return i % k }
	case "descending":
		return func(id int64) int64 { return -id }
	case "single":
		return func(id int64) int64 {
			if id == 16384 {
				return 1
			}
			return 0
		}
	case "alternating":
		return func(id int64) int64 { return id % 2 }
	case "single_tail":
		return func(id int64) int64 {
			switch id {
			case 32767:
				return 2
			case 16384:
				return 1
			default:
				return 0
			}
		}
	case "alternating_tail":
		return func(id int64) int64 {
			if id == 32767 {
				return 2
			}
			return id % 2
		}
	case "three":
		return func(id int64) int64 { return id * 40503 % 65537 % 3 }
	case "seven":
		return func(id int64) int64 { return id * 40503 % 65537 % 7 }
	case "many":
		return func(id int64) int64 { return id * 40503 % 65537 % 23 }
	case "boundary":
		return func(id int64) int64 { return id % 128 }
	case "overflow":
		return func(id int64) int64 {
			if id == 0 {
				return 128
			}
			return id % 128
		}
	case "distinct":
		return func(id int64) int64 { return id * 40503 % 65537 }
	case "expensive":
		return func(id int64) int64 {
			for range 32 {
				id = (id*48271 + 1) % 2147483647
			}
			return id % 23
		}
	case "mixed":
		return func(id int64) int64 { return id % 23 }
	default:
		panic(layout)
	}
}

type entry struct{ key, value int64 }

// Keep comparison counting out of both the timer and the memory sample.
func comparisons(layout string, ids, expected []int64) int {
	extract := projection(layout, len(ids))
	rows := make([]entry, len(ids))
	for i, id := range ids {
		rows[i] = entry{extract(id), id}
	}
	count := 0
	slices.SortStableFunc(rows, func(a, b entry) int {
		count++
		return cmp.Compare(a.key, b.key)
	})
	for i, row := range rows {
		if row.value != expected[i] {
			panic(layout)
		}
	}
	return count
}

func apply(name string, extract func(int64) int64, xs []int64) {
	switch name {
	case "sort", "heap":
		slices.Sort(xs)
	case "list", "merge":
		slices.SortStableFunc(xs, cmp.Compare[int64])
	case "by":
		slices.SortFunc(xs, func(a, b int64) int { return cmp.Compare(b, a) })
	case "project":
		slices.SortStableFunc(xs, func(a, b int64) int { return cmp.Compare(a%23, b%23) })
	case "key", "key_merge":
		tmp := make([]entry, len(xs))
		for i, v := range xs {
			tmp[i] = entry{extract(v), v}
		}
		slices.SortStableFunc(tmp, func(a, b entry) int { return cmp.Compare(a.key, b.key) })
		for i, v := range tmp {
			xs[i] = v.value
		}
	case "shuffle":
		state := int64(42)
		for width := int64(len(xs)); width > 1; width-- {
			buckets := 2147483646 / width
			for {
				state = state * 48271 % 2147483647
				if (state-1)/width < buckets {
					break
				}
			}
			j := (state - 1) % width
			xs[width-1], xs[j] = xs[j], xs[width-1]
		}
	default:
		panic(name)
	}
}

func main() {
	runtime.GOMAXPROCS(1)
	debug.SetGCPercent(-1)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	type benchmark struct{ name, layout string }
	cases := []benchmark{
		{"sort", "mixed"}, {"list", "mixed"},
		{"sort", "unique"}, {"list", "unique"},
		{"sort", "duplicates"}, {"list", "duplicates"},
		{"sort", "sorted"}, {"list", "sorted"},
		{"sort", "reverse"}, {"list", "reverse"},
		{"heap", "mixed"}, {"merge", "mixed"}, {"by", "mixed"},
		{"project", "mixed"}, {"key", "mixed"}, {"shuffle", "mixed"},
	}
	if len(os.Args) > 1 && os.Args[1] == "keys" {
		cases = []benchmark{
			{"key", "single"}, {"key_merge", "single"},
			{"key", "alternating"}, {"key_merge", "alternating"},
			{"key", "expensive"}, {"key_merge", "expensive"},
			{"key", "mixed"}, {"key_merge", "mixed"},
		}
	}
	groups := len(os.Args) > 1 && os.Args[1] == "groups"
	if groups {
		cases = nil
		for _, name := range []string{"single", "alternating", "single_tail", "alternating_tail", "three", "seven", "many", "expensive", "boundary", "overflow", "distinct"} {
			cases = append(cases, benchmark{"key", name}, benchmark{"key_merge", name})
		}
	}
	fallback := len(os.Args) > 1 && os.Args[1] == "fallback"
	sizes := []int{0, 256, 32768}
	if fallback {
		sizes = []int{0, 256, 1023, 1024, 32768}
	}
	for _, n := range sizes {
		if fallback {
			layouts := []string{"below", "at", "late", "middle", "early", "cycle", "double", "distinct", "descending"}
			if n == 0 {
				layouts = []string{"late"}
			}
			if n == 32768 {
				layouts = append(layouts, "single", "alternating", "single_tail", "alternating_tail", "three", "seven", "many", "expensive")
			}
			cases = nil
			for _, layout := range layouts {
				cases = append(cases, benchmark{"key", layout})
			}
		}
		for _, tc := range cases {
			name, layout := tc.name, tc.layout
			var extract func(int64) int64
			if name == "key" || name == "key_merge" {
				extract = projection(layout, n)
			}
			input := make([]int64, n)
			for i := range input {
				if groups || fallback {
					input[i] = int64(i)
					continue
				}
				switch layout {
				case "sorted", "single", "alternating", "expensive":
					input[i] = int64(i)
				case "reverse":
					input[i] = int64(n - i)
				case "unique":
					input[i] = int64((i*7919 + 17) % n)
				case "duplicates":
					input[i] = int64((i*7919 + 17) % n % 11)
				case "mixed":
					input[i] = int64((i*7919 + 17) % n % 1021)
				default:
					panic(layout)
				}
			}
			expected := slices.Clone(input)
			apply(name, extract, expected)
			var before, after runtime.MemStats
			probe := slices.Clone(input)
			runtime.ReadMemStats(&before)
			apply(name, extract, probe)
			runtime.ReadMemStats(&after)
			if !slices.Equal(probe, expected) {
				panic(name)
			}
			reps := map[int]int{0: 16384, 256: 128, 1023: 32, 1024: 32, 32768: 2}[n]
			times := make([]int64, 9)
			for sample := range times {
				batch := make([][]int64, reps)
				for i := range batch {
					batch[i] = slices.Clone(input)
				}
				start := time.Now()
				for _, data := range batch {
					apply(name, extract, data)
				}
				times[sample] = time.Since(start).Nanoseconds() / int64(reps)
				for _, data := range batch {
					if !slices.Equal(data, expected) {
						panic(name)
					}
				}
			}
			slices.Sort(times)
			fmt.Fprintln(os.Stderr, n, name, layout, times[0], times[4], times[8], after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
			if (groups || fallback) && name == "key" {
				fmt.Fprintln(os.Stderr, "comparisons", n, layout, comparisons(layout, input, expected))
			}
			if err := binary.Write(out, binary.LittleEndian, expected); err != nil {
				panic(err)
			}
			runtime.GC()
		}
	}
}
