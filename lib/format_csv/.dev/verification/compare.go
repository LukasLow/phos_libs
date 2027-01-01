// Optional Go reference, not a Legacy build/test dependency.
package main

import (
	"encoding/csv"
	"flag"
	"fmt"
	"strings"
)

func main() {
	emit := flag.Bool("legacy", false, "emit a Legacy program for exactly the same inputs")
	flag.Parse()
	cases := []struct{ name, input string }{
		{"ordinary", "a,b,c"},
		{"empty-fields", ",,"},
		{"trailing-empty", "a,"},
		{"quoted-empty", "\"\""},
		{"quotes", "\"a\"\"b\",,"},
		{"unicode", "ä🙂中é"},
		{"embedded-lf", "\"a\nb\",tail\n"},
		{"embedded-crlf", "\"a\r\nb\",tail\r\n"},
		{"embedded-cr", "\"a\rb\",tail"},
		{"empty-input", ""},
		{"blank-lf", "\n"},
		{"blank-crlf", "\r\n"},
		{"space-only", " "},
		{"final-bare-cr", "x\r"},
		{"internal-bare-cr", "x\ry"},
		{"second-record", "x\ny"},
		{"leading-blank", "\nvalue"},
		{"trailing-blank", "x\r\n\r\n"},
		{"after-quote", "\"x\" \n"},
	}
	if *emit {
		fmt.Println("import csv\n\ndef main():")
	}
	for _, tc := range cases {
		if *emit {
			fmt.Printf("    print(%q, csv:parse_record(%q))\n", tc.name, tc.input)
			continue
		}
		reader := csv.NewReader(strings.NewReader(tc.input))
		reader.FieldsPerRecord = -1
		records, err := reader.ReadAll()
		fmt.Printf("%s: %q, err=%v\n", tc.name, records, err)
	}
}
