// Optional baseline for ranges.hl. Only the Go standard library is needed.
package main

import "fmt"

func workload(span interval) {
	var offsets uint64
	var prefix int64
	for step := range int64(1000000) {
		point := (step*37)%97 - 48
		offset, _ := span.offset(point)
		offsets ^= offset
		cursor, ok := span.intersect(interval{point, point + 15})
		if ok {
			for range 4 {
				item, _ := cursor.next()
				prefix += item
			}
		}
	}
	fmt.Println(offsets, prefix)
}
