// Optional Go reference for the benchmark fixtures (all within Legacy limits).
// Build this file alone. No external diff implementation is required.
package main

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"strconv"
	"strings"
)

type span struct {
	kind       string
	a, b, c, d int
}

// Keep a persistent chain of matches per diagonal. Gaps between matches
// become one edit each, so no table of predecessor coordinates is needed.
type match struct {
	x, y, n int
	prev    *match
}

type path struct {
	x    int
	last *match
}

func compare(a, b []string) []span {
	row := []path{{}}
	var next []path
	for depth := 0; ; depth++ {
		next = next[:0]
		for col := 0; col <= depth; col++ {
			p := path{}
			if col > 0 {
				p = row[col-1]
				p.x++
			}
			if col < len(row) && row[col].x >= p.x {
				p = row[col]
			}
			x, y := p.x, p.x+depth-2*col
			for x < len(a) && y < len(b) && a[x] == b[y] {
				x++
				y++
			}
			if x > p.x {
				p.last = &match{p.x, y - (x - p.x), x - p.x, p.last}
				p.x = x
			}
			if x == len(a) && y == len(b) {
				return spans(p.last, x, y)
			}
			next = append(next, p)
		}
		row, next = next, row
	}
}

func spans(last *match, x, y int) []span {
	var result []span
	for {
		i, j := 0, 0
		if last != nil {
			i, j = last.x+last.n, last.y+last.n
		}
		if i != x || j != y {
			kind := "Replace"
			if i == x {
				kind = "Insert"
			} else if j == y {
				kind = "Remove"
			}
			result = append(result, span{kind, i, x, j, y})
		}
		if last == nil {
			break
		}
		x, y = last.x, last.y
		result = append(result, span{"Equal", x, i, y, j})
		last = last.prev
	}
	slices.Reverse(result)
	return result
}

func lines(s string) []string {
	rows := strings.SplitAfter(s, "\n")
	if rows[len(rows)-1] == "" {
		rows = rows[:len(rows)-1]
	}
	return rows
}

func region(lo, hi int) string {
	if lo == hi {
		return strconv.Itoa(lo) + ",0"
	}
	if hi == lo+1 {
		return strconv.Itoa(hi)
	}
	return strconv.Itoa(lo+1) + "," + strconv.Itoa(hi-lo)
}

func unified(before, after string, context int) string {
	if before == after {
		return ""
	}
	a, b := lines(before), lines(after)
	changes := slices.DeleteFunc(compare(a, b), func(s span) bool { return s.kind == "Equal" })
	var out strings.Builder
	out.WriteString("--- a\n+++ b\n")
	write := func(prefix byte, rows []string) {
		for _, line := range rows {
			out.WriteByte(prefix)
			out.WriteString(line)
			if !strings.HasSuffix(line, "\n") {
				out.WriteString("\n\\ No newline at end of file\n")
			}
		}
	}
	for len(changes) > 0 {
		end := 1
		for end < len(changes) && changes[end].a-changes[end-1].b <= 2*context {
			end++
		}
		first, last := changes[0], changes[end-1]
		lo, hi := max(0, first.a-context), min(len(a), last.b+context)
		fmt.Fprintf(&out, "@@ -%s +%s @@\n", region(lo, hi), region(max(0, first.c-context), min(len(b), last.d+context)))
		for _, s := range changes[:end] {
			write(' ', a[lo:s.a])
			write('-', a[s.a:s.b])
			write('+', b[s.c:s.d])
			lo = s.b
		}
		write(' ', a[lo:hi])
		changes = changes[end:]
	}
	return out.String()
}

// A one-row LCS recurrence over Unicode scalars, independent of Myers.
func ratio(a, b []rune) float64 {
	if len(a)+len(b) == 0 {
		return 1
	}
	row := make([]int, len(b)+1)
	for _, x := range a {
		prev := 0
		for j, y := range b {
			old := row[j+1]
			if x == y {
				row[j+1] = prev + 1
			} else {
				row[j+1] = max(old, row[j])
			}
			prev = old
		}
	}
	return float64(2*row[len(b)]) / float64(len(a)+len(b))
}

func closeMatches(query string, choices []string, k int, cutoff float64) []string {
	type hit struct {
		value float64
		word  string
	}
	a := []rune(query)
	best := make([]hit, 0, k+1)
	for _, word := range choices {
		v := ratio(a, []rune(word))
		if v < cutoff {
			continue
		}
		i := len(best)
		for i > 0 && best[i-1].value < v {
			i--
		}
		if i < k {
			best = slices.Insert(best, i, hit{v, word})
			best = best[:min(k, len(best))]
		}
	}
	result := make([]string, len(best))
	for i, entry := range best {
		result[i] = strings.Clone(entry.word)
	}
	return result
}

func read(name string) string {
	data, err := os.ReadFile(name)
	if err != nil {
		panic(err)
	}
	return string(data)
}

func bareLines(s string) []string {
	if s == "" {
		return nil
	}
	return strings.Split(strings.TrimSuffix(s, "\n"), "\n")
}

func main() {
	runs, err := strconv.Atoi(os.Args[1])
	if err != nil {
		panic(err)
	}
	left, right := read("left"), read("right")
	total := 0
	var initial runtime.MemStats
	probe := func(done bool) {
		if len(os.Args) == 2 {
			return
		}
		if !done {
			runtime.ReadMemStats(&initial)
			return
		}
		var final runtime.MemStats
		runtime.ReadMemStats(&final)
		fmt.Fprintln(os.Stderr, final.Mallocs-initial.Mallocs, final.TotalAlloc-initial.TotalAlloc)
	}
	switch read("operation") {
	case "compare":
		a, b := bareLines(left), bareLines(right)
		var script []span
		probe(false)
		for range runs {
			script = compare(a, b)
			total += len(script)
		}
		probe(true)
		fmt.Println(total)
		for _, s := range script {
			fmt.Println(s.kind, s.a, s.b, s.c, s.d)
		}
	case "unified":
		var patch string
		probe(false)
		for range runs {
			patch = unified(left, right, 3)
			total += len(patch)
		}
		probe(true)
		fmt.Println(total)
		fmt.Println(patch)
	case "close":
		choices := bareLines(right)
		var found []string
		probe(false)
		for range runs {
			found = closeMatches(left, choices, 10, 0.6)
			total += len(found)
		}
		probe(true)
		fmt.Println(total)
		for _, word := range found {
			fmt.Println(word)
		}
	default:
		panic("unknown operation")
	}
}
