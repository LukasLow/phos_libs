// Standalone competitive baseline. A preallocated ring for known window widths.
package main

import (
	"flag"
	"fmt"
	"runtime"
	"slices"
	"testing"
	"time"
)

type ring struct {
	data       []int64
	head, size int
}

func (q *ring) pushBack(v int64) (int64, bool) {
	if q.size == len(q.data) {
		return v, false
	}
	i := q.head + q.size
	if i >= len(q.data) {
		i -= len(q.data)
	}
	q.data[i] = v
	q.size++
	return 0, true
}

func (q *ring) pushFront(v int64) (int64, bool) {
	if q.size == len(q.data) {
		return v, false
	}
	if q.head == 0 {
		q.head = len(q.data)
	}
	q.head--
	q.data[q.head] = v
	q.size++
	return 0, true
}

func (q *ring) popFront() (int64, bool) {
	if q.size == 0 {
		return 0, false
	}
	v := q.data[q.head]
	q.head++
	if q.head == len(q.data) {
		q.head = 0
	}
	q.size--
	return v, true
}

func (q *ring) popBack() (int64, bool) {
	if q.size == 0 {
		return 0, false
	}
	q.size--
	i := q.head + q.size
	if i >= len(q.data) {
		i -= len(q.data)
	}
	return q.data[i], true
}

func (q *ring) window(width, pairs int) int64 {
	var total int64
	for i := 0; i < pairs; i++ {
		v, ok := q.popFront()
		if !ok {
			v = -1
		}
		total += v
		q.pushBack(int64(i + width))
	}
	for i := 0; i < pairs; i++ {
		v, ok := q.popBack()
		if !ok {
			v = -1
		}
		total += v
		q.pushFront(int64(i))
	}
	for q.size > 0 {
		v, _ := q.popFront()
		total += v
	}
	return total
}

// Go reserves exactly width slots, so even 65535 fills the physical ring.
func (q *ring) turn(distance int) int64 {
	if q.size != len(q.data) {
		panic("not full")
	}
	if q.size > 1 {
		q.head = (q.head - distance%q.size + q.size) % q.size
	}
	value, ok := q.popBack()
	if !ok {
		value = -1
	}
	q.pushBack(value)
	return value
}

func (q *ring) contiguous() []int64 {
	if q.head+q.size <= len(q.data) {
		return q.data[q.head : q.head+q.size]
	}
	// One new front element before a dense prefix is the hot case here.
	if q.head == len(q.data)-1 {
		first := q.data[q.head]
		copy(q.data[1:q.size], q.data[:q.size-1])
		q.data[0] = first
	} else {
		slices.Reverse(q.data[:q.head])
		slices.Reverse(q.data[q.head:])
		slices.Reverse(q.data)
	}
	q.head = 0
	return q.data[:q.size]
}

func workload(width, mode int) (int64, int) {
	q := ring{data: make([]int64, width)}
	var total int64
	if mode == 3 {
		for step := 0; step < width; step++ {
			q.pushFront(int64(step))
			view := q.contiguous()
			total += view[len(view)/2]
		}
		return total, cap(q.data)
	}
	for i := 0; i < width; i++ {
		q.pushBack(int64(i))
	}
	if mode == 0 {
		return q.window(width, 262144), cap(q.data)
	}
	rounds := 8192
	if width > 64 {
		rounds = 16
	}
	if mode == 1 {
		for i := 0; i < rounds; i++ {
			total += q.turn(width/4 + 1)
			total += q.turn(1 - width/4)
		}
	} else {
		for step := 0; step < rounds; step++ {
			last, ok := q.popBack()
			if !ok {
				last = -1
			}
			total += last
			q.pushFront(int64(step + width))
			view := q.contiguous()
			if len(view) > 0 {
				total += view[len(view)/2]
			}
		}
	}
	for i := 0; i < width; i++ {
		v, _ := q.popBack()
		total += int64(i+1) * v
	}
	return total, cap(q.data)
}

func main() {
	check := flag.Bool("check", false, "check allocations and results without timing")
	flag.Parse()
	for mode, widths := range [][]int{
		{0, 64, 65536},
		{0, 64, 65535, 65536},
		{0, 64, 65536},
		{512, 1024, 2048},
	} {
		for _, width := range widths {
			var total int64
			var slots int
			for sample := 0; !*check && sample < 8; sample++ {
				start := time.Now()
				total, slots = workload(width, mode)
				elapsed := time.Since(start)
				fmt.Println(mode, width, sample, total, elapsed.Nanoseconds(), slots)
			}
			// Keep garbage from previous cases out of the allocation probe.
			runtime.GC()
			allocs := testing.AllocsPerRun(1, func() {
				value, capacity := workload(width, mode)
				if !*check && (value != total || capacity != slots) {
					panic("inconsistent workload result")
				}
				total, slots = value, capacity
			})
			fmt.Println(mode, width, "alloc", total, allocs, slots)
		}
	}
}
