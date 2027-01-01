// Optional Go semantic reference; not part of Legacy's build or test dependencies.
package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"slices"
	"strconv"
	"strings"
	"unicode/utf16"
)

type sample struct {
	name, value, specialToken string
}

type difference struct {
	name, token, wantLegacy string
}

func validSamples() []sample {
	controls := make([]rune, 32)
	for index := range controls {
		controls[index] = rune(index)
	}
	return []sample{
		{"empty", "", ""},
		{"ascii", "abc XYZ 123", ""},
		{"all-C0", string(controls), ""},
		{"quotes-slash", "\"\\/a/b", "\"\\\"\\\\\\/a\\/b\""},
		{"unicode-combining", "é😀e\u0301👩🏽‍💻🇩🇪", ""},
		{"scalar-widths", "\u007f\u0080\u07ff\u0800\ud7ff\ue000\uffff\U00010000\U0010ffff", ""},
		{"html-and-separators", "</script>&\u2028\u2029", ""},
		{"replacement-BOM", "\ufffd\ufeff", ""},
	}
}

func differenceSamples() []difference {
	return []difference{
		{"lone-high", "\"\\uD800\"", "Err(InvalidSurrogate(1))"},
		{"lone-low", "\"\\uDC00\"", "Err(InvalidSurrogate(1))"},
		{"high-then-ASCII", "\"\\uD800\\u0041\"", "Err(InvalidSurrogate(7))"},
		{"two-high", "\"\\uD800\\uD800\"", "Err(InvalidSurrogate(7))"},
		{"low-then-high", "\"\\uDC00\\uD800\"", "Err(InvalidSurrogate(1))"},
		{"high-then-escape", "\"\\uD800\\n\"", "Err(InvalidSurrogate(1))"},
		{"leading-space", " \"x\"", "Err(ExpectedQuote(0))"},
		{"trailing-space", "\"x\" ", "Err(TrailingInput(3))"},
		{"trailing-token", "\"x\"true", "Err(TrailingInput(3))"},
		{"malformed-hex", "\"\\u12g4\"", "Err(InvalidHex(5))"},
		{"raw-control", "\"a\x00\"", "Err(RawControl(2))"},
	}
}

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func tokens(tc sample) []string {
	first, err := json.Marshal(tc.value)
	must(err)
	var buf bytes.Buffer
	enc := json.NewEncoder(&buf)
	enc.SetEscapeHTML(false)
	must(enc.Encode(tc.value))
	var b strings.Builder
	b.WriteByte('"')
	for _, unit := range utf16.Encode([]rune(tc.value)) {
		fmt.Fprintf(&b, "\\u%04X", unit)
	}
	b.WriteByte('"')
	values := []string{string(first), strings.TrimSuffix(buf.String(), "\n"), b.String()}
	if tc.specialToken != "" {
		values = append(values, tc.specialToken)
	}
	for _, token := range values {
		var got string
		must(json.Unmarshal([]byte(token), &got))
		if got != tc.value {
			panic("invalid reference token " + tc.name)
		}
	}
	return values
}

func legacyList(value string) string {
	points := []rune(value)
	parts := make([]string, len(points))
	for i, point := range points {
		parts[i] = strconv.FormatInt(int64(point), 10)
	}
	return "[" + strings.Join(parts, ", ") + "]"
}

func emit() {
	fmt.Print("import json text\n\ndef main():\n")
	for _, tc := range validSamples() {
		fmt.Printf("    match json:encode_string(text:encode(%s)):\n", legacyList(tc.value))
		fmt.Print("        Ok(encoded): print(encoded)\n        Err(error): print(error)\n")
		for _, token := range tokens(tc) {
			fmt.Printf("    match json:decode_string(text:encode(%s)):\n", legacyList(token))
			fmt.Print("        Ok(decoded): print(text:code_points(decoded))\n        Err(error): print(error)\n")
		}
	}
	for _, tc := range differenceSamples() {
		fmt.Printf("    print(json:decode_string(text:encode(%s)))\n", legacyList(tc.token))
	}
}

func verify(path string) {
	data, err := os.ReadFile(path)
	must(err)
	lines := strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
	at := 0
	next := func() string {
		if at >= len(lines) {
			panic("missing Legacy output")
		}
		line := lines[at]
		at++
		return line
	}
	encodes, decodes := 0, 0
	for _, tc := range validSamples() {
		literal := next()
		var decoded string
		must(json.Unmarshal([]byte(literal), &decoded))
		if decoded != tc.value {
			panic("Legacy encode differs in Unicode values: " + tc.name)
		}
		encodes++
		ref := tokens(tc)
		for range ref {
			var points []rune
			must(json.Unmarshal([]byte(next()), &points))
			if !slices.Equal(points, []rune(tc.value)) {
				panic("Legacy decode differs in Unicode values: " + tc.name)
			}
			decodes++
		}
		if tc.name == "html-and-separators" {
			fmt.Printf("HTML/JS separators: Go default=%q Go SetEscapeHTML(false)=%q Legacy=%q; same decoded Unicode\n", ref[0], ref[1], literal)
		}
	}
	fmt.Printf("valid Unicode: %d encodes and %d decodes matched Go\n", encodes, decodes)
	for _, tc := range differenceSamples() {
		legacy := next()
		if legacy != tc.wantLegacy {
			panic("Legacy strict contract changed: " + tc.name + " " + legacy)
		}
		var value string
		err := json.Unmarshal([]byte(tc.token), &value)
		fmt.Printf("%s: Go value=%q error=%v; Legacy=%s\n", tc.name, value, err, legacy)
	}
	if at != len(lines) {
		panic("unexpected extra Legacy output")
	}
}

func main() {
	emitFlag := flag.Bool("legacy", false, "emit Legacy source from the Go cases")
	verifyPath := flag.String("verify", "", "check actual Legacy stdout against Go")
	flag.Parse()
	switch {
	case *emitFlag && *verifyPath == "":
		emit()
	case !*emitFlag && *verifyPath != "":
		verify(*verifyPath)
	default:
		panic("choose -legacy or -verify FILE")
	}
}
