package main

import (
	"fmt"
	"maps"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

type cost struct {
	nanos        int64
	count, bytes uint64
}
type profile struct{ build, lookup, changes, clone, merge, materialize, remove, total cost }

var memory bool
var verify = true

func (c *cost) measure(work func()) {
	if memory {
		var before, after runtime.MemStats
		runtime.ReadMemStats(&before)
		work()
		runtime.ReadMemStats(&after)
		c.count += after.Mallocs - before.Mallocs
		c.bytes += after.TotalAlloc - before.TotalAlloc
		return
	}
	start := time.Now()
	work()
	c.nanos += time.Since(start).Nanoseconds()
}

type input struct {
	n        int
	paths    []string
	changed  []int
	expected []int
}

func makeInput(n int, shape string) *input {
	in := &input{n: n}
	added := 0
	switch shape {
	case "one":
		added = 1
	case "disjoint":
		added = n
	case "sparse":
		added = (n + 255) / 256
		for i := 0; i < n; i += 256 {
			in.changed = append(in.changed, i)
		}
	case "replace":
		for i := 0; i < n; i += 4 {
			in.changed = append(in.changed, i)
		}
	default:
		panic("unknown shape")
	}
	for i := 0; i < n+added; i++ {
		in.paths = append(in.paths, fmt.Sprintf("src/pkg%d/module%d.hl", i%53, i))
		in.expected = append(in.expected, i)
		if i >= n {
			in.changed = append(in.changed, i)
		}
	}
	for _, i := range in.changed {
		in.expected[i] = -i - 1
	}
	return in
}

func run(p *profile, mode string, in *input) int {
	paths := in.paths[:in.n]
	n, total := len(paths), 0
	p.total.measure(func() {
		if mode == "ordered" {
			total = orderedOverlay(p, in)
			return
		}
		var items, changes, view map[string]int
		p.build.measure(func() {
			items = make(map[string]int, n)
			for i, key := range paths {
				items[strings.Clone(key)] = i
			}
		})
		if mode == "symbols" {
			p.lookup.measure(func() {
				for i := 0; i < n*3; i++ {
					at := i * 137 % n
					value, ok := items[paths[at]]
					if !ok || value != at {
						panic(at)
					}
					total += value
				}
			})
			return
		}
		p.changes.measure(func() {
			changes = make(map[string]int)
			for _, i := range in.changed {
				changes[strings.Clone(in.paths[i])] = -i - 1
			}
		})
		p.materialize.measure(func() {
			p.clone.measure(func() { view = maps.Clone(items) })
			p.merge.measure(func() { maps.Copy(view, changes) })
		})
		p.remove.measure(func() {
			for i, key := range in.paths {
				value, ok := view[key]
				if !ok || value != in.expected[i] {
					panic(key)
				}
				delete(view, key)
				total += value
			}
			if len(view) != 0 {
				panic("remove")
			}
		})
		runtime.KeepAlive(items)
	})
	return total
}

func main() {
	n, _ := strconv.Atoi(os.Args[2])
	repeats, _ := strconv.Atoi(os.Args[3])
	mode, shape, ok := strings.Cut(os.Args[1], "/")
	if !ok {
		shape = "replace"
	}
	in := makeInput(n, shape)
	expected := run(&profile{}, mode, in)
	verify = false
	var p profile
	for i := 0; i < repeats; i++ {
		if run(&p, mode, in) != expected {
			panic("result")
		}
	}
	memory = true
	var m profile
	if run(&m, mode, in) != expected {
		panic("memory")
	}
	fmt.Println(expected)
	for _, row := range []struct {
		name          string
		timing, alloc cost
	}{
		{"build", p.build, m.build}, {"lookup", p.lookup, m.lookup}, {"changes", p.changes, m.changes},
		{"clone", p.clone, m.clone}, {"merge", p.merge, m.merge}, {"materialize", p.materialize, m.materialize},
		{"remove", p.remove, m.remove}, {"total", p.total, m.total},
	} {
		fmt.Println(row.name, row.timing.nanos/int64(repeats), row.alloc.count, row.alloc.bytes)
	}
}
