// Shared by the two optional environment benchmarks.
package main

import (
	"os"
	"slices"
	"strings"
	"unicode/utf8"
)

type entry struct{ name, value string }

func snapshot(copyStrings bool) []entry {
	raw := os.Environ()
	result := make([]entry, 0, len(raw))
	for _, s := range raw {
		key, val, ok := strings.Cut(s, "=")
		if !ok || !utf8.ValidString(s) {
			panic("invalid synthetic environment")
		}
		if copyStrings {
			key, val = strings.Clone(key), strings.Clone(val)
		}
		result = append(result, entry{key, val})
	}
	slices.SortStableFunc(result, func(a, b entry) int { return strings.Compare(a.name, b.name) })
	return result
}
