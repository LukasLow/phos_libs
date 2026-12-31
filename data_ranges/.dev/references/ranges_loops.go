// The same three in-process loops and order as ranges_loops.hl.
package main

import (
	"fmt"
	"time"
)

func workload(span interval) {
	var points []int64
	var windows, views []interval
	for step := range int64(99) {
		point := (step*37)%97 - 48
		window := interval{point, point + 15}
		points = append(points, point)
		windows = append(windows, window)
		clipped, _ := span.intersect(window)
		views = append(views, clipped)
	}

	var offsets uint64
	before := time.Now()
	for range 10001 {
		for _, point := range points {
			offset, _ := span.offset(point)
			offsets ^= offset
		}
	}
	offsetNS := time.Since(before).Nanoseconds()

	var first, last int64
	before = time.Now()
	for range 10001 {
		for _, window := range windows {
			if overlap, ok := span.intersect(window); ok {
				first ^= overlap.first
				last ^= overlap.last
			}
		}
	}
	intersectNS := time.Since(before).Nanoseconds()

	var prefix int64
	before = time.Now()
	for range 10001 {
		for _, clipped := range views {
			cursor := clipped
			for range 4 {
				item, _ := cursor.next()
				prefix ^= item
			}
		}
	}
	cursorNS := time.Since(before).Nanoseconds()
	fmt.Println(offsets, first, last, prefix)
	fmt.Println(offsetNS, intersectNS, cursorNS)
}
