// Read each possible split through Go's encoding/csv.
package main

import (
	"bytes"
	"encoding/csv"
	"encoding/json"
	"io"
	"os"
)

func main() {
	wire, err := io.ReadAll(os.Stdin)
	if err != nil {
		panic(err)
	}
	out := json.NewEncoder(os.Stdout)
	for cut := 1; cut <= len(wire); cut++ {
		reader := csv.NewReader(io.MultiReader(bytes.NewReader(wire[:cut]), bytes.NewReader(wire[cut:])))
		reader.FieldsPerRecord = -1
		rows, err := reader.ReadAll()
		if err != nil {
			panic(err)
		}
		if err := out.Encode(rows); err != nil {
			panic(err)
		}
	}
}
