// The standard library provides the sextet transform, but no UU line framing.
package main

import (
	"bytes"
	"encoding/base64"
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

var encoding = base64.NewEncoding(" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_").WithPadding(base64.NoPadding)

func encode(data []byte) (string, bool) {
	if len(data) > 45 {
		return "", false
	}
	var padded [45]byte
	copy(padded[:], data)
	size := 3 * ((len(data) + 2) / 3)
	result := make([]byte, 2+encoding.EncodedLen(size))
	result[0] = byte(len(data) + 32)
	encoding.Encode(result[1:], padded[:size])
	result[len(result)-1] = '\n'
	return string(result), true
}

func decode(line string) ([]byte, bool) {
	if len(line) == 0 || len(line) > 63 {
		return nil, false
	}
	if strings.HasSuffix(line, "\n") {
		line = strings.TrimSuffix(line[:len(line)-1], "\r")
	}
	line = strings.ReplaceAll(line, "`", " ")
	if len(line) == 0 || line[0] < 32 || line[0] > 77 {
		return nil, false
	}
	size := int(line[0]) - 32
	if len(line) != 1+4*((size+2)/3) {
		return nil, false
	}
	data, err := encoding.DecodeString(line[1:])
	if err != nil || len(data) != 3*((size+2)/3) {
		return nil, false
	}
	for _, pad := range data[size:] {
		if pad != 0 {
			return nil, false
		}
	}
	return data[:size], true
}

func main() {
	count, err := strconv.Atoi(os.Args[1])
	if err != nil {
		panic(err)
	}
	data, err := os.ReadFile("data")
	if err != nil {
		panic(err)
	}
	encoded, err := os.ReadFile("line")
	if err != nil {
		panic(err)
	}
	line := string(encoded)
	valid := os.Args[3] == ""
	var packed [60]byte
	var raw [45]byte
	var stats runtime.MemStats
	allocations := len(os.Args) > 4
	if allocations {
		runtime.ReadMemStats(&stats)
	}
	start := time.Now()
	switch os.Args[2] {
	case "encode":
		for i := 0; i < count; i++ {
			text, ok := encode(data)
			if ok != valid || (ok && text != line) {
				panic("encode")
			}
		}
	case "decode":
		for i := 0; i < count; i++ {
			raw, ok := decode(line)
			if ok != valid || (ok && !bytes.Equal(raw, data)) {
				panic("decode")
			}
		}
	case "pack":
		payload := encoded[1 : len(encoded)-1]
		for i := 0; i < count; i++ {
			var padded [45]byte
			copy(padded[:], data)
			encoding.Encode(packed[:len(payload)], padded[:3*((len(data)+2)/3)])
			if !bytes.Equal(packed[:len(payload)], payload) {
				panic("pack")
			}
		}
	case "unpack":
		payload := encoded[1 : len(encoded)-1]
		for i := 0; i < count; i++ {
			n, err := encoding.Decode(raw[:], payload)
			ok := err == nil && n == 3*((len(data)+2)/3)
			if ok {
				for _, pad := range raw[len(data):n] {
					if pad != 0 {
						ok = false
					}
				}
			}
			if ok != valid || (ok && !bytes.Equal(raw[:len(data)], data)) {
				panic("unpack")
			}
		}
	case "roundtrip":
		for i := 0; i < count; i++ {
			text, ok := encode(data)
			if !ok || text != line {
				panic("encode")
			}
			raw, ok := decode(text)
			if !ok || !bytes.Equal(raw, data) {
				panic("decode")
			}
		}
	default:
		panic("unknown mode")
	}
	if allocations {
		var after runtime.MemStats
		runtime.ReadMemStats(&after)
		fmt.Println(after.Mallocs-stats.Mallocs, after.TotalAlloc-stats.TotalAlloc)
	} else {
		fmt.Println(time.Since(start).Nanoseconds())
	}
}
