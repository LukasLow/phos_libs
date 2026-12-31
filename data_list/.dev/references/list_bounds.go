// Standalone sort.Search reference; not part of building/testing Legacy.
package main

import (
	"fmt"
	"math/bits"
	"sort"
)

func main() {
	for _, size := range []int{131071, 131072, 131073} {
		for _, fixture := range []struct {
			layout          string
			zeroEnd, oneEnd int
		}{
			{"equal", 0, size},
			{"prefix", size - 2, size - 1},
			{"suffix", 1, 2},
			{"middle", 1, size - 1},
		} {
			items := make([]int64, size+2)
			items[0], items[size+1] = 99, -99
			view := items[1 : size+1]
			for i := range view {
				switch {
				case i < fixture.zeroEnd:
					view[i] = 0
				case i < fixture.oneEnd:
					view[i] = 1
				default:
					view[i] = 2
				}
			}
			for target := int64(-1); target <= 3; target++ {
				lowerCount, upperCount := 0, 0
				lower := sort.Search(size, func(i int) bool {
					lowerCount++
					return view[i] >= target
				})
				upper := sort.Search(size, func(i int) bool {
					upperCount++
					return view[i] > target
				})
				if lowerCount > bits.Len(uint(size)) || upperCount > bits.Len(uint(size)) {
					panic("unexpected comparison count")
				}
				fmt.Printf("%d,%s,%d,%d,%d,%d,%d\n", size, fixture.layout, target, lower, upper, lowerCount, upperCount)
			}
		}
	}
}
