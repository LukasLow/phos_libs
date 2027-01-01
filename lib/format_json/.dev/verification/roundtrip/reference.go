// Standalone ordinary local JSON roundtrip evidence, not a build dependency.
package main

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strconv"
	"strings"
)

var documents = []string{
	`{ "active": true, "count": 12, "name": "München", "note": null, "price": 12.5 }`,
	`[ "Berlin", 3, 0.125, false, null, {"a":[1,2],"z":"Grün"} ]`,
	`{ "ok": true, "station": {"city":"東京","open":false}, "values":[{"label":"café","v":-4},{"label":"rot","v":2}] }`,
}

func roundtrip(source string) []byte {
	decoder := json.NewDecoder(strings.NewReader(source))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		panic(err)
	}
	var trailing any
	if err := decoder.Decode(&trailing); err != io.EOF {
		panic("expected complete single document")
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		panic(err)
	}
	return encoded
}

func main() {
	if len(os.Args) != 3 {
		panic("expected mode and rounds")
	}
	if os.Args[1] == "verify" {
		for _, document := range documents {
			fmt.Println(string(roundtrip(document)))
		}
		return
	}
	if os.Args[1] != "roundtrip" {
		panic("unknown mode")
	}
	rounds, err := strconv.Atoi(os.Args[2])
	if err != nil || rounds <= 0 {
		panic("invalid rounds")
	}
	var digest int64
	docs, total := 0, 0
	for i := 0; i < rounds; i++ {
		for _, document := range documents {
			encoded := roundtrip(document)
			for _, value := range encoded {
				digest = (digest*131 + int64(value)) % 1000000007
			}
			docs++
			total += len(encoded)
		}
	}
	fmt.Println(digest, docs, total)
}
