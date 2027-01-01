// Independent Go baseline for toml:parse_strings. Input, like Str, is valid UTF-8.
package main

import (
	"strconv"
	"strings"
	"unicode/utf8"
)

type entry struct {
	key, raw        string
	at, value, line int
}

type failure struct {
	kind     string
	at, line int
}

func skipSpace(s string, i int) int {
	for i < len(s) && (s[i] == ' ' || s[i] == '\t') {
		i++
	}
	return i
}

func bare(c byte) bool {
	return '0' <= c && c <= '9' || 'A' <= c && c <= 'Z' ||
		'a' <= c && c <= 'z' || c == '_' || c == '-'
}

// Return the first byte past an escape, or -1. ParseUint with explicit
// base 16 rejects signs, prefixes and separators within the fixed width.
func escapeEnd(s string, i int) int {
	if i+1 == len(s) {
		return -1
	}
	n := 4
	switch s[i+1] {
	case 'b', 't', 'n', 'f', 'r', '"', '\\':
		return i + 2
	case 'U':
		n = 8
	case 'u':
	default:
		return -1
	}
	end := i + 2 + n
	if end > len(s) {
		return -1
	}
	cp, err := strconv.ParseUint(s[i+2:end], 16, 32)
	if err != nil || !utf8.ValidRune(rune(cp)) {
		return -1
	}
	return end
}

// Borrow ranges here. Copy only after syntax, limits and uniqueness checks.
func scanLine(s string, start, line int) (entry, failure) {
	fail := func(kind string, i int) (entry, failure) {
		return entry{}, failure{kind, start + i, line}
	}
	for i := 0; i < len(s); i++ {
		if s[i] == 127 || s[i] < 32 && s[i] != '\t' {
			return fail("InvalidCharacter", i)
		}
	}
	k := skipSpace(s, 0)
	if k == len(s) || s[k] == '#' {
		return entry{}, failure{}
	}
	switch s[k] {
	case '[', '"', '\'':
		return fail("UnsupportedSyntax", k)
	}
	end := k
	for end < len(s) && bare(s[end]) {
		end++
	}
	if k == end {
		return fail("InvalidKey", k)
	}
	eq := skipSpace(s, end)
	if eq < len(s) && s[eq] == '.' {
		return fail("UnsupportedSyntax", eq)
	}
	if eq == len(s) || s[eq] != '=' {
		return fail("ExpectedEquals", eq)
	}
	v := skipSpace(s, eq+1)
	if v == len(s) || s[v] == '#' {
		return fail("ExpectedString", v)
	}
	q := s[v]
	if q != '"' && q != '\'' || v+2 < len(s) && s[v+1] == q && s[v+2] == q {
		return fail("UnsupportedSyntax", v)
	}
	for i := v + 1; i < len(s); {
		if s[i] == q {
			rest := skipSpace(s, i+1)
			if rest < len(s) && s[rest] != '#' {
				return fail("TrailingText", rest)
			}
			return entry{s[k:end], s[v : i+1], start + k, start + v, line}, failure{}
		}
		if q == '"' && s[i] == '\\' {
			next := escapeEnd(s, i)
			if next < 0 {
				return fail("InvalidEscape", i)
			}
			i = next
		} else {
			i++
		}
	}
	return fail("UnterminatedString", v)
}

func parse(source string, maxBytes, maxEntries int) ([]entry, failure) {
	if maxBytes < 0 || maxBytes > 1048576 || maxEntries < 0 || maxEntries > 4096 {
		return nil, failure{kind: "InvalidLimits"}
	}
	if len(source) > maxBytes {
		return nil, failure{kind: "InputLimitExceeded", at: maxBytes}
	}
	var rows []entry
	seen := make(map[string]bool)
	for line, start := 1, 0; start < len(source); line++ {
		s, tail, lf := strings.Cut(source[start:], "\n")
		if lf {
			s = strings.TrimSuffix(s, "\r")
		}
		row, err := scanLine(s, start, line)
		if err.kind != "" {
			return nil, err
		}
		start = len(source) - len(tail)
		if row.key == "" {
			continue
		}
		if len(rows) == maxEntries {
			return nil, failure{"EntryLimitExceeded", row.at, line}
		}
		if seen[row.key] {
			return nil, failure{"DuplicateKey", row.at, line}
		}
		row.key = strings.Clone(row.key)
		row.raw = strings.Clone(row.raw)
		seen[row.key] = true
		rows = append(rows, row)
	}
	return rows, failure{}
}
