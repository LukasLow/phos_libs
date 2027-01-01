package main

import (
	"encoding/csv"
	"encoding/json"
	"os"
)

func main() {
	reader := csv.NewReader(os.Stdin)
	reader.FieldsPerRecord = -1
	rows, err := reader.ReadAll()
	if err != nil {
		panic(err)
	}
	if rows == nil {
		rows = [][]string{}
	}
	if err := json.NewEncoder(os.Stdout).Encode(rows); err != nil {
		panic(err)
	}
}
