// Optional independent reference checker for std:log.
// Uses only Go's standard library; not a Cargo test or build dependency.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"reflect"
	"strings"
	"unicode"
	"unicode/utf8"
)

type field struct {
	Name  string `json:"name"`
	Value string `json:"value"`
}

type event struct {
	Level   string  `json:"level"`
	Message string  `json:"message"`
	Fields  []field `json:"fields"`
}

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, format+"\n", args...)
	os.Exit(1)
}

func main() {
	data, err := io.ReadAll(os.Stdin)
	if err != nil {
		fail("read: %v", err)
	}
	if !utf8.Valid(data) || !bytes.HasSuffix(data, []byte("\n")) ||
		bytes.Count(data, []byte("\n")) != 1 {
		fail("expected exactly one UTF-8 physical line including print's newline")
	}
	line := data[:len(data)-1]
	for _, ch := range string(line) {
		if unicode.IsControl(ch) || strings.ContainsRune("\u061c\u200e\u200f\u2028\u2029\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069", ch) {
			fail("literal control/line-direction character U+%04X", ch)
		}
	}

	const marker = "SYNTHETIC-SECRET-NOT-FOR-LOG"
	// Visit every decoded string token. Unlike unmarshalling into a struct,
	// this also observes a value later overwritten by a duplicate object key.
	// An encoded spelling of the marker must not bypass the check.
	tokens := json.NewDecoder(bytes.NewReader(data))
	for {
		token, err := tokens.Token()
		if err == io.EOF {
			break
		}
		if err != nil {
			fail("JSON token: %v", err)
		}
		if value, ok := token.(string); ok && strings.Contains(value, marker) {
			fail("synthetic secret present after JSON decoding")
		}
	}
	if bytes.Contains(line, []byte(marker)) {
		fail("synthetic secret present in raw JSON")
	}

	reader := json.NewDecoder(bytes.NewReader(data))
	reader.DisallowUnknownFields()
	var got event
	if err := reader.Decode(&got); err != nil {
		fail("decode: %v", err)
	}
	var extra json.RawMessage
	if err := reader.Decode(&extra); err != io.EOF {
		fail("expected exactly one JSON document, trailing decode: %v", err)
	}

	control := "ctrl:\x00\r\n\t\"\\\x7f\u0085\u2028\u202e🙂"
	want := event{
		Level:   "WARN",
		Message: "PUBLIC-MESSAGE-MARKER " + control,
		Fields: []field{
			{Name: "duplicate", Value: "before"},
			{Name: "duplicate", Value: "[REDACTED]"},
			{Name: "duplicate", Value: "after"},
			{Name: control, Value: control},
			{Name: "PUBLIC-NAME-MARKER", Value: "[REDACTED]"},
			{Name: "empty", Value: ""},
		},
	}
	if !reflect.DeepEqual(got, want) {
		fail("decoded record differs from expected level, message or ordered fields")
	}
	fmt.Println("one JSON document; 6 fields in order; control round-trip; no decoded secret")
}
