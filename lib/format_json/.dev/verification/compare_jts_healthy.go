// Independent Go semantic reference for the additional healthy pinned rows.
// Decode with UseNumber and require EOF; compare decoded values and exact
// number lexemes, not Go's byte serialization or general key-order policy.
package main

import (
	"bufio"
	"bytes"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"reflect"
	"strings"
)

func decode(data []byte) (any, error) {
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	var value any
	if err := d.Decode(&value); err != nil {
		return nil, err
	}
	var next any
	if err := d.Decode(&next); err != io.EOF {
		return nil, fmt.Errorf("expected EOF")
	}
	return value, nil
}

func main() {
	f, err := os.Open("../references/json_documents_jts_healthy.tsv")
	if err != nil {
		panic(err)
	}
	defer f.Close()
	scanner := bufio.NewScanner(f)
	count := 0
	for scanner.Scan() {
		row := strings.Split(scanner.Text(), "\t")
		if len(row) != 4 || !strings.HasPrefix(row[0], "y_") {
			panic("fixture")
		}
		raw, err := hex.DecodeString(row[2])
		if err != nil {
			panic(err)
		}
		compact, err := hex.DecodeString(row[3])
		if err != nil {
			panic(err)
		}
		a, err := decode(raw)
		if err != nil {
			panic(err)
		}
		b, err := decode(compact)
		if err != nil {
			panic(err)
		}
		if !reflect.DeepEqual(a, b) {
			panic(row[0])
		}
		count++
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
	if count != 14 {
		panic("fixture count")
	}
	fmt.Printf("%d healthy pinned exact-lexeme semantic references matched Go\n", count)
}
