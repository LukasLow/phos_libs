// Optional, single-threaded encoding/json reference for the matrix.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"runtime"
	"strconv"
	"time"
)

func check(err error) {
	if err != nil {
		panic(err)
	}
}

func parse(data []byte) any {
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	var v, extra any
	check(d.Decode(&v))
	if d.Decode(&extra) != io.EOF {
		panic("trailing data")
	}
	return v
}

type chunks struct {
	data  []byte
	width int
}

func (c *chunks) Read(p []byte) (int, error) {
	if len(c.data) == 0 {
		return 0, io.EOF
	}
	n := copy(p, c.data[:min(len(c.data), c.width)])
	c.data = c.data[n:]
	return n, nil
}

// Decoder.Token checks structure and omits commas and colons. Recover
// them only when preparing the borrowed input list for the fragment test.
func read(data []byte, width int, separators bool, emit func(json.Token)) {
	d := json.NewDecoder(&chunks{data, width})
	d.UseNumber()
	for {
		before := d.InputOffset()
		t, err := d.Token()
		if err == io.EOF {
			return
		}
		check(err)
		if separators {
			span := bytes.TrimLeft(data[before:d.InputOffset()], " \t\n\r")
			if span[0] == ',' || span[0] == ':' {
				emit(json.Delim(span[0]))
			}
		}
		emit(t)
	}
}

func encode(value any) []byte {
	if d, ok := value.(json.Delim); ok {
		return []byte{byte(d)}
	}
	output, err := json.Marshal(value)
	check(err)
	return output
}

func main() {
	mode, op := os.Args[1], os.Args[2]
	data, err := os.ReadFile(os.Args[3])
	check(err)
	rounds, err := strconv.Atoi(os.Args[4])
	check(err)
	width, err := strconv.Atoi(os.Args[5])
	check(err)
	if width <= 0 || rounds <= 0 {
		panic("positive width and rounds required")
	}
	var tree any
	var tokens []json.Token
	if op == "write" {
		tree = parse(data)
	}
	if op == "fragments" {
		read(data, width, true, func(v json.Token) { tokens = append(tokens, v) })
	}
	execute := func(verify bool) int {
		switch op {
		case "number":
			if !json.Valid(data) {
				panic("invalid number document")
			}
			if verify {
				fmt.Println(true)
			}
			return 1
		case "parse":
			v := parse(data)
			if verify {
				fmt.Println(string(encode(v)))
			}
			return 1
		case "write", "roundtrip":
			v := tree
			if op == "roundtrip" {
				v = parse(data)
			}
			out := encode(v)
			if verify {
				fmt.Println(string(out))
			}
			return len(out)
		case "read":
			count := 0
			read(data, width, false, func(t json.Token) {
				if verify {
					fmt.Println(string(encode(t)))
				}
				count++
			})
			return count
		case "fragments":
			size := 0
			previous := false
			for _, token := range tokens {
				_, delimiter := token.(json.Delim)
				part := encode(token)
				if previous && !delimiter {
					part = append([]byte{' '}, part...)
				}
				previous = !delimiter
				if verify {
					fmt.Print(string(part))
				}
				size += len(part)
			}
			if verify {
				fmt.Println()
			}
			return size
		default:
			panic("unknown operation")
		}
	}
	if mode == "verify" {
		if execute(true) != execute(false) {
			panic("inconsistent result size")
		}
		return
	}
	for i := 0; i < 3; i++ {
		execute(false)
	}
	var before, after runtime.MemStats
	var begin time.Time
	switch mode {
	case "time":
		begin = time.Now()
	case "count":
		runtime.ReadMemStats(&before)
	default:
		panic("unknown mode")
	}
	total := 0
	for i := 0; i < rounds; i++ {
		total += execute(false)
	}
	if mode == "time" {
		elapsed := time.Since(begin).Nanoseconds()
		fmt.Println(total, elapsed)
	} else {
		runtime.ReadMemStats(&after)
		fmt.Fprintln(os.Stderr, after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc)
		fmt.Println(total)
	}
}
