// Independent reference and cost comparison. Uses only the Go standard library.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"runtime"
	"slices"
	"sort"
	"strings"
	"text/template"
	"text/template/parse"
	"time"
)

func compile(source string) *template.Template {
	return template.Must(template.New("ref").Option("missingkey=error").Parse(source))
}

func execute(t *template.Template, out io.Writer, data any) {
	if err := t.Execute(out, data); err != nil {
		panic(err)
	}
}

func vectors() {
	// Pair semantic building blocks, without parsing Legacy or using its output.
	parts := [][2]string{
		{"abc", "abc"}, {"🙂", "🙂"}, {"{{}}", "{{print \"{}\"}}"}, {"{v}", "{{.v}}"},
		{"{html:v}", "{{html .v}}"}, {"{u.name}", "{{.u.name}}"},
		{"{?u.name}{raw}{/}", "{{if .u.name}}{{.raw}}{{end}}"},
		{"{?blank}{missing}{/}", "{{if .blank}}{{.missing}}{{end}}"},
		{"{#items}{html:.}{/}", "{{range .items}}{{html .}}{{end}}"},
		{"{#items}{.}{#items}{.}{/}{.}{/}", "{{range .items}}{{.}}{{range $.items}}{{.}}{{end}}{{.}}{{end}}"},
	}
	enc := json.NewEncoder(os.Stdout)
	for _, name := range []string{"", "Ada"} {
		data := map[string]any{"v": "<ä&>\"'", "u": map[string]string{"name": name}, "blank": "", "raw": "{v}", "items": []string{"A", "<", "🙂"}}
		for _, a := range parts {
			for _, b := range parts {
				var out strings.Builder
				execute(compile(a[1]+b[1]), &out, data)
				if err := enc.Encode([]string{a[0] + b[0], name, out.String()}); err != nil {
					panic(err)
				}
			}
		}
	}
}

func measure(n int, op string, run func()) {
	run()
	repeats := 1000
	if strings.HasPrefix(op, "keys-") {
		repeats = 32
	} else if n == 4096 && strings.HasPrefix(op, "shape-") {
		repeats = 4
	} else if n == 4096 {
		repeats = 8
	}
	var samples []int64
	for i := 0; i < 7; i++ {
		start := time.Now()
		for j := 0; j < repeats; j++ {
			run()
		}
		samples = append(samples, time.Since(start).Nanoseconds()/int64(repeats))
	}
	sort.Slice(samples, func(i, j int) bool { return samples[i] < samples[j] })
	runtime.GC()
	run()
	var a, b runtime.MemStats
	runtime.ReadMemStats(&a)
	for j := 0; j < repeats; j++ {
		run()
	}
	runtime.ReadMemStats(&b)
	fmt.Printf("%d %s %d %d %d %.2f %.2f\n", n, op, samples[3], samples[0], samples[6], float64(b.Mallocs-a.Mallocs)/float64(repeats), float64(b.TotalAlloc-a.TotalAlloc)/float64(repeats))
}

// Equivalent work on the placeholder-only subset. All valid tokens are ASCII,
// so the expected scalar offset equals the byte position. Return the index
// of the first invalid span, or -1 on success. Result strings own their bytes.
type span struct {
	begin, end, offset int
}

func checkedKeys(source string, tokens []span) ([]string, int) {
	var keys []string
	seen := make(map[string]struct{})
	at := 0
	for i, t := range tokens {
		if t.begin != at || t.offset != at || t.end <= at || t.end > len(source) || t.end-at < 3 ||
			source[at] != '{' || source[t.end-1] != '}' {
			return nil, i
		}
		name := source[at+1 : t.end-1]
		for j := 0; j < len(name); j++ {
			b := name[j]
			if !(b == '_' || b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || j > 0 && b >= '0' && b <= '9') {
				return nil, i
			}
		}
		if _, found := seen[name]; !found {
			seen[name] = struct{}{}
			keys = append(keys, strings.Clone(name))
		}
		at = t.end
	}
	if at != len(source) {
		return nil, len(tokens)
	}
	return keys, -1
}

func keySets() {
	for _, distinct := range []int{1, 8, 9, 256, 4096} {
		expected := make([]string, distinct)
		for i := range expected {
			expected[i] = fmt.Sprintf("k%04d", distinct-1-i)
		}
		var pattern strings.Builder
		tokens := make([]span, 4096)
		for i := range tokens {
			at := pattern.Len()
			pattern.WriteString("{" + expected[i%distinct] + "}")
			tokens[i] = span{at, pattern.Len(), at}
		}
		source := pattern.String()
		measure(len(tokens), fmt.Sprintf("keys-%d", distinct), func() {
			keys, bad := checkedKeys(source, tokens)
			if bad != -1 || !slices.Equal(keys, expected) {
				panic("wrong key order or validation")
			}
		})
		tokens[4095].offset++
		if _, bad := checkedKeys(source, tokens); bad != 4095 {
			panic("offset")
		}
		tokens[4095].offset--
		at := tokens[4095].begin + 1
		if _, bad := checkedKeys(source[:at]+"0"+source[at+1:], tokens); bad != 4095 {
			panic("identifier")
		}
	}
}

func keyShapes(path string) {
	data, err := os.ReadFile(path)
	if err != nil {
		panic(err)
	}
	for _, line := range strings.Split(strings.TrimSuffix(string(data), "\n"), "\n") {
		fields := strings.Split(line, "\t")
		label, source, expected := fields[0], fields[1], strings.Fields(fields[2])
		var tokens []span
		for at := 0; at < len(source); {
			end := strings.IndexByte(source[at:], '}')
			if end < 0 {
				panic("missing terminator")
			}
			tokens = append(tokens, span{at, at + end + 1, at})
			at += end + 1
		}
		measure(len(tokens), label, func() {
			keys, bad := checkedKeys(source, tokens)
			if bad != -1 || !slices.Equal(keys, expected) {
				panic(label)
			}
		})
	}
}

func main() {
	if len(os.Args) > 1 && os.Args[1] == "shapes" {
		keyShapes(os.Args[2])
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "keys" {
		keySets()
		return
	}
	if len(os.Args) > 1 {
		vectors()
		return
	}
	for _, n := range []int{0, 16, 4096} {
		value := "ä<&🙂"
		values := map[string]string{"x": value}
		pattern := strings.Repeat("{{.x}}", n)
		expected := strings.Repeat(value, n)
		plan := compile(pattern)
		measure(n, "compile", func() {
			if len(compile(pattern).Tree.Root.Nodes) != n {
				panic("tokens")
			}
		})
		measure(n, "render", func() {
			var out strings.Builder
			out.Grow(len(expected))
			execute(plan, &out, values)
			if out.String() != expected {
				panic("render")
			}
		})
		measure(n, "keys", func() {
			// Only direct field actions occur in this fixture.
			seen := make(map[string]bool)
			var keys []string
			for _, node := range plan.Tree.Root.Nodes {
				field := node.(*parse.ActionNode).Pipe.Cmds[0].Args[0].(*parse.FieldNode).Ident[0]
				if !seen[field] {
					seen[field] = true
					keys = append(keys, field)
				}
			}
			if n == 0 && len(keys) != 0 || n > 0 && (len(keys) != 1 || keys[0] != "x") {
				panic("keys")
			}
		})
		var sink bytes.Buffer
		sink.Grow(len(expected))
		measure(n, "write", func() {
			sink.Reset()
			execute(plan, &sink, values)
			if sink.String() != expected {
				panic("write")
			}
		})
		block := compile("{{if .x}}{{range .items}}{{html .}}{{end}}{{end}}")
		items := make([]string, n)
		for i := range items {
			items[i] = value
		}
		data := map[string]any{"x": value, "items": items}
		escaped := strings.Repeat("ä&lt;&amp;🙂", n)
		measure(n, "blocks", func() {
			var out strings.Builder
			out.Grow(len(escaped))
			execute(block, &out, data)
			if out.String() != escaped {
				panic("blocks")
			}
		})
	}
}
