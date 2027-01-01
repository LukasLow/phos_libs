package main

import (
	"runtime"
	"slices"
	"strings"
)

// A sorted, independently owned snapshot for this workload. Sorted inputs
// are consumed linearly. A position index supports removal in input order.
type binding struct {
	key   string
	value int
}

func compare(a, b binding) int { return strings.Compare(a.key, b.key) }

func orderedOverlay(p *profile, in *input) int {
	var base, delta, rows []binding
	var positions map[string]int
	p.build.measure(func() {
		base = make([]binding, in.n)
		for i, key := range in.paths[:in.n] {
			base[i] = binding{strings.Clone(key), i}
		}
		slices.SortFunc(base, compare)
	})
	p.changes.measure(func() {
		delta = make([]binding, len(in.changed))
		for j, i := range in.changed {
			delta[j] = binding{strings.Clone(in.paths[i]), -i - 1}
		}
		slices.SortFunc(delta, compare)
	})
	p.materialize.measure(func() {
		rows = make([]binding, 0, len(base)+len(delta))
		for _, old := range base {
			for len(delta) > 0 && delta[0].key < old.key {
				rows = append(rows, delta[0])
				delta = delta[1:]
			}
			if len(delta) > 0 && delta[0].key == old.key {
				rows = append(rows, delta[0])
				delta = delta[1:]
			} else {
				rows = append(rows, binding{strings.Clone(old.key), old.value})
			}
		}
		rows = append(rows, delta...)
		delta = nil
		positions = make(map[string]int, len(rows))
		for i, row := range rows {
			positions[row.key] = i
		}
	})
	if verify {
		if len(rows) != len(in.paths) || !slices.IsSortedFunc(rows, compare) {
			panic("unordered result")
		}
		for _, row := range base {
			if in.paths[row.value] != row.key {
				panic("changed base")
			}
		}
	}
	total := 0
	p.remove.measure(func() {
		for i, key := range in.paths {
			pos, ok := positions[key]
			if !ok || rows[pos].key != key || rows[pos].value != in.expected[i] {
				panic(key)
			}
			total += rows[pos].value
			rows[pos] = binding{}
			delete(positions, key)
		}
		if len(positions) != 0 {
			panic("remove")
		}
	})
	runtime.KeepAlive(base)
	return total
}
