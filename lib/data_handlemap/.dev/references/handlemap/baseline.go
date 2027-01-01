// Independent Go baseline for main.hl. No external packages.
package main

import (
	"fmt"
	"reflect"
	"time"
)

type slot struct {
	value      int64
	generation uint32
	live       bool
	next       int
}

type table struct {
	slots       []slot
	head, count int
}

// Match Legacy's checked additions in the measured checksum reductions.
// The two unpacked uint32 halves themselves sum to at most 2^33 - 2.
func addWord(a, b uint64) uint64 {
	sum := a + b
	if sum < a {
		panic("unsigned overflow")
	}
	return sum
}

func addInt(a, b int64) int64 {
	sum := a + b
	if (a^sum)&(b^sum) < 0 {
		panic("signed overflow")
	}
	return sum
}

func pack(index int, generation uint32) uint64 {
	return uint64(generation)<<32 | uint64(index)
}

func unpack(key uint64) (uint32, uint32) {
	return uint32(key), uint32(key >> 32)
}

func (t *table) insert(value int64) uint64 {
	i := t.head
	if i < 0 {
		i = len(t.slots)
		if uint64(i) > 0xffffffff {
			return 0
		}
		t.slots = append(t.slots, slot{generation: 1})
	} else {
		if i >= len(t.slots) || t.slots[i].live {
			return 0
		}
		t.head = t.slots[i].next
	}
	s := &t.slots[i]
	s.live, s.value = true, value
	t.count++
	return pack(i, s.generation)
}

func (t *table) valid(key uint64) bool {
	i, generation := unpack(key)
	return t.check(int64(i), int64(generation))
}

func (t *table) check(i, generation int64) bool {
	return i >= 0 && i < int64(len(t.slots)) && int64(t.slots[i].generation) == generation && t.slots[i].live
}

func (t *table) get(key uint64) int64 {
	if !t.valid(key) {
		return -1
	}
	return t.slots[uint32(key)].value
}

func (t *table) remove(key uint64) int64 {
	if !t.valid(key) {
		return -1
	}
	i := int(uint32(key))
	s := &t.slots[i]
	value := s.value
	s.value, s.live = 0, false
	if s.generation < 0xffffffff {
		s.generation++
		s.next, t.head = t.head, i
	}
	t.count--
	return value
}

func (t *table) keys() []uint64 {
	if t.count == 0 {
		return nil
	}
	result := make([]uint64, 0, t.count)
	for i, s := range t.slots {
		if s.live {
			result = append(result, pack(i, s.generation))
		}
	}
	return result
}

func workload(count, repeats int) int64 {
	var checksum int64
	for run := 0; run < repeats; run++ {
		t := table{head: -1}
		for i := 0; i < count; i++ {
			if t.insert(addInt(int64(i), int64(run))) == 0 {
				return -1
			}
		}
		for _, key := range t.keys() {
			value := t.get(key)
			old := t.remove(key)
			fresh := t.insert(addInt(old, 1))
			if t.valid(key) || !t.valid(fresh) {
				return -1
			}
			checksum = addInt(checksum, addInt(value, old))
		}
		checksum = addInt(checksum, int64(t.count))
	}
	return checksum
}

// Keep the callback controls indirect. Production Go uses the direct functions.
//
//go:noinline
func measure(count, repeats int, encode func(int, uint32) uint64, decode func(uint64) (uint32, uint32)) {
	t := table{head: -1}
	indices := make([]int, count)
	growth := 0
	for i := range indices {
		previous := cap(t.slots)
		t.insert(int64(i))
		indices[i] = i
		if previous != cap(t.slots) {
			growth++
		}
	}
	current := t.keys()
	fmt.Println("storage", count, growth, cap(t.slots)*int(reflect.TypeFor[slot]().Size()), cap(current)*8)
	for sample := 0; sample < 8; sample++ {
		start := time.Now()
		result := workload(count, repeats)
		elapsed := time.Since(start)
		fmt.Println("total", count, sample, result, elapsed.Nanoseconds())
	}
	if count == 0 {
		return
	}
	for sample := 0; sample < 8; sample++ {
		var keySum uint64
		start := time.Now()
		for run := 0; run < repeats; run++ {
			for _, key := range t.keys() {
				keySum = addWord(keySum, key)
			}
		}
		elapsed := time.Since(start)
		fmt.Println("keys", count, sample, keySum, elapsed.Nanoseconds())

		var packed uint64
		start = time.Now()
		for run := 0; run < repeats; run++ {
			generation := uint32(run + 1)
			for _, i := range indices {
				packed = addWord(packed, pack(i, generation))
			}
		}
		elapsed = time.Since(start)
		fmt.Println("pack", count, sample, packed, elapsed.Nanoseconds())

		var parts int64
		start = time.Now()
		for run := 0; run < repeats; run++ {
			for _, key := range current {
				index, generation := unpack(key)
				parts = addInt(parts, int64(index)+int64(generation))
			}
		}
		elapsed = time.Since(start)
		fmt.Println("unpack", count, sample, parts, elapsed.Nanoseconds())

		packed = 0
		start = time.Now()
		for run := 0; run < repeats; run++ {
			generation := uint32(run + 1)
			for _, i := range indices {
				packed = addWord(packed, encode(i, generation))
			}
		}
		elapsed = time.Since(start)
		fmt.Println("pack_fn", count, sample, packed, elapsed.Nanoseconds())

		parts = 0
		start = time.Now()
		for run := 0; run < repeats; run++ {
			for _, key := range current {
				index, generation := decode(key)
				parts = addInt(parts, int64(index)+int64(generation))
			}
		}
		elapsed = time.Since(start)
		fmt.Println("unpack_fn", count, sample, parts, elapsed.Nanoseconds())

		packed = 0
		start = time.Now()
		for run := 0; run < repeats; run++ {
			generation := uint32(run + 1)
			for _, i := range indices {
				packed += pack(i, generation)
			}
		}
		elapsed = time.Since(start)
		fmt.Println("pack_wrap", count, sample, packed, elapsed.Nanoseconds())

		parts = 0
		start = time.Now()
		for run := 0; run < repeats; run++ {
			for _, key := range current {
				index, generation := unpack(key)
				parts += int64(index) + int64(generation)
			}
		}
		elapsed = time.Since(start)
		fmt.Println("unpack_wrap", count, sample, parts, elapsed.Nanoseconds())

		var reused int64
		start = time.Now()
		for run := 0; run < repeats; run++ {
			for i, key := range current {
				old := t.remove(key)
				current[i] = t.insert(addInt(old, 1))
				reused = addInt(reused, old)
			}
		}
		elapsed = time.Since(start)
		fmt.Println("reuse", count, sample, reused, elapsed.Nanoseconds())
	}
}

func measureValidation(count, repeats int) {
	t := table{head: -1}
	type probe struct{ index, generation int64 }
	probes := make([]probe, count)
	keys := make([]uint64, count)
	for i := range probes {
		if t.insert(int64(i)) != pack(i, 1) {
			panic("initial key")
		}
	}
	for i := range probes {
		query, generation := i, uint32(1)
		switch i % 4 {
		case 1, 2:
			if t.remove(pack(i, 1)) != int64(i) {
				panic("removal")
			}
			if i%4 == 1 {
				if t.insert(int64(i)) != pack(i, 2) {
					panic("reuse")
				}
			} else {
				generation = 2
			}
		case 3:
			query += count
		}
		probes[i] = probe{int64(query), int64(generation)}
		key := pack(query, generation)
		keys[i] = key
		expected := i%4 == 0
		if t.check(probes[i].index, probes[i].generation) != expected || t.valid(key) != expected {
			panic("validity")
		}
		if !expected && (t.get(key) != -1 || t.remove(key) != -1) {
			panic("invalid access")
		}
	}
	for sample := 0; sample < 8; sample++ {
		var hits int64
		start := time.Now()
		for run := 0; run < repeats; run++ {
			for _, p := range probes {
				if t.check(p.index, p.generation) {
					hits = addInt(hits, 1)
				}
			}
		}
		elapsed := time.Since(start)
		fmt.Println("check", count, sample, hits, elapsed.Nanoseconds())

		hits = 0
		start = time.Now()
		for run := 0; run < repeats; run++ {
			for _, key := range keys {
				if t.valid(key) {
					hits = addInt(hits, 1)
				}
			}
		}
		elapsed = time.Since(start)
		fmt.Println("valid", count, sample, hits, elapsed.Nanoseconds())
	}
}

func main() {
	fmt.Println("F2 go")
	measure(0, 65536, pack, unpack)
	for _, count := range []int{128, 16384} {
		repeats := 65536 / count
		measure(count, repeats, pack, unpack)
		measureValidation(count, repeats)
	}
}
