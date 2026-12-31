// Regenerate from this directory with go run map.go > map.txt
package main

import (
	"fmt"
	"maps"
	"slices"
)

func main() {
	items := map[string]int{}
	for i := 0; i < 4096; i++ {
		key := fmt.Sprintf("src/%d.hl", (i*137+i/11)%521)
		if i%5 == 0 {
			delete(items, key)
		} else {
			items[key] = i
		}
		if i%251 == 0 {
			fmt.Println(i, len(items))
		}
	}
	for i := 0; i < 521; i++ {
		key := fmt.Sprintf("src/%d.hl", i)
		value, ok := items[key]
		if !ok {
			value = -1
		}
		fmt.Println(i, value, value)
	}
	copy := maps.Clone(items)
	maps.Copy(copy, map[string]int{"src/9.hl": -2, "new": 64})
	for _, key := range slices.Sorted(maps.Keys(copy)) {
		fmt.Println(key, copy[key])
	}
	fmt.Println("Ok(" + fmt.Sprint(len(items)) + ")")
}
