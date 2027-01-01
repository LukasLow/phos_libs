// Independent stdlib reference for the pinned, limited JSONTestSuite subset.
// Run from checkout root; no dependencies beyond Go stdlib.
package main

import (
	"bufio"
	"bytes"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"reflect"
	"sort"
	"strings"
	"unicode/utf8"
)

type number string
type member struct {
	name  string
	value any
}
type object []member
type array []any

// Independent Go Token stream, no Legacy algorithm; depth cap is safe for
// these small fixtures. Reject duplicate decoded keys rather than map overwrite.
func value(d *json.Decoder, depth int) (any, error) {
	if depth > 128 {
		return nil, errors.New("depth")
	}
	t, err := d.Token()
	if err != nil {
		return nil, err
	}
	switch k := t.(type) {
	case json.Number:
		return number(k.String()), nil
	case json.Delim:
		switch k {
		case '[':
			result := array{}
			for d.More() {
				v, err := value(d, depth+1)
				if err != nil {
					return nil, err
				}
				result = append(result, v)
			}
			close, err := d.Token()
			if err != nil || close != json.Delim(']') {
				return nil, errors.New("array")
			}
			return result, nil
		case '{':
			result := object{}
			seen := map[string]bool{}
			for d.More() {
				raw, err := d.Token()
				if err != nil {
					return nil, err
				}
				name, ok := raw.(string)
				if !ok || seen[name] {
					return nil, errors.New("duplicate/key")
				}
				seen[name] = true
				v, err := value(d, depth+1)
				if err != nil {
					return nil, err
				}
				result = append(result, member{name, v})
			}
			close, err := d.Token()
			if err != nil || close != json.Delim('}') {
				return nil, errors.New("object")
			}
			return result, nil
		}
		return nil, errors.New("delimiter")
	default:
		return t, nil
	}
}

func parse(data []byte) (any, error) {
	if !utf8.Valid(data) {
		return nil, errors.New("utf8")
	}
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	v, err := value(d, 0)
	if err != nil {
		return nil, err
	}
	if _, err := d.Token(); err != io.EOF {
		return nil, errors.New("trailing")
	}
	return v, nil
}

func sortedValue(v any) any {
	switch value := v.(type) {
	case object:
		result := make(object, len(value))
		for i, item := range value {
			result[i] = member{item.name, sortedValue(item.value)}
		}
		sort.Slice(result, func(i, j int) bool { return result[i].name < result[j].name })
		return result
	case array:
		result := make(array, len(value))
		for i, child := range value {
			result[i] = sortedValue(child)
		}
		return result
	default:
		return v
	}
}

func checkWriter() {
	f, err := os.Open("../references/json_writer_expected.tsv")
	if err != nil {
		panic(err)
	}
	defer f.Close()
	scanner := bufio.NewScanner(f)
	count := 0
	for scanner.Scan() {
		fields := strings.Split(scanner.Text(), "\t")
		values := make([]any, 3)
		for i := range values {
			data, err := hex.DecodeString(fields[i+1])
			if err != nil {
				panic(err)
			}
			values[i], err = parse(data)
			if err != nil {
				panic(err)
			}
		}
		if !reflect.DeepEqual(values[0], values[1]) || !reflect.DeepEqual(sortedValue(values[0]), values[2]) {
			panic("writer semantic/order mismatch: " + fields[0])
		}
		count++
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
	fmt.Printf("%d writer compact/sorted exact-lexeme semantic references matched Go\n", count)
}

func main() {
	invalidOffsets := map[string]int{
		"n_array_a_invalid_utf8.json":           2,
		"n_string_invalid-utf-8-in-escape.json": 4,
	}
	count := 0
	for _, path := range []string{"json_documents_jts.tsv", "json_documents_generated.tsv"} {
		f, err := os.Open("../references/" + path)
		if err != nil {
			panic(err)
		}
		s := bufio.NewScanner(f)
		for s.Scan() {
			row := strings.Split(s.Text(), "\t")
			data, err := hex.DecodeString(row[2])
			if err != nil {
				panic(err)
			}
			if at, ok := invalidOffsets[row[0]]; ok {
				if at >= len(data) || !utf8.Valid(data[:at]) {
					panic("wrong UTF-8 prefix: " + row[0])
				}
				if r, width := utf8.DecodeRune(data[at:]); r != utf8.RuneError || width != 1 {
					panic("expected malformed UTF-8: " + row[0])
				}
				delete(invalidOffsets, row[0])
			}
			_, err = parse(data)
			if (err == nil) != (row[1] == "true") {
				panic(fmt.Sprintf("%s: %v", row[0], err))
			}
			count++
		}
		if err := s.Err(); err != nil {
			panic(err)
		}
		if err := f.Close(); err != nil {
			panic(err)
		}
	}
	if len(invalidOffsets) != 0 {
		panic("missing malformed UTF-8 cases")
	}
	// Exact value witness used in Legacy's semantic test.
	v, err := parse([]byte(`{"name": -0e+1,"x":[null,true,false, "\uD83D\uDE00"],"z":{}}`))
	if err != nil {
		panic(err)
	}
	o := v.(object)
	a := o[1].value.(array)
	if len(o) != 3 || o[0].name != "name" || o[0].value != number("-0e+1") || o[1].name != "x" || len(a) != 4 || a[0] != nil || a[1] != true || a[2] != false || a[3] != "😀" || o[2].name != "z" || len(o[2].value.(object)) != 0 {
		panic("semantic witness")
	}
	fmt.Printf("%d selected byte documents and nested semantic witness matched Go\n", count)
	checkWriter()
}
