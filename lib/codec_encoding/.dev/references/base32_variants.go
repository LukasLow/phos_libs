// Independent fixture generator: go run base32_variants.go > base32_variants.psv
package main

import (
	"encoding/base32"
	"encoding/hex"
	"fmt"
)

func main() {
	modes := []struct {
		name  string
		codec *base32.Encoding
	}{
		{"Standard", base32.StdEncoding},
		{"StandardRaw", base32.StdEncoding.WithPadding(base32.NoPadding)},
		{"Hex", base32.HexEncoding},
		{"HexRaw", base32.HexEncoding.WithPadding(base32.NoPadding)},
	}
	cases := [][]byte{nil, []byte("f"), []byte("fo"), []byte("foo"), []byte("foob"), []byte("fooba"), []byte("foobar"), {255}, {0, 0, 0, 0, 0}, {82, 148, 165, 41, 74}}
	var state uint32 = 0x5e88d7
	for n := 0; n <= 40; n++ {
		v := make([]byte, n)
		for i := range v {
			state = 1664525*state + 1013904223
			v[i] = byte(state >> 24)
		}
		cases = append(cases, v)
	}
	all := make([]byte, 256)
	for i := range all {
		all[i] = byte(i)
	}
	cases = append(cases, all)
	for _, m := range modes {
		for _, v := range cases {
			encoded := m.codec.EncodeToString(v)
			decoded, err := m.codec.DecodeString(encoded)
			if err != nil || hex.EncodeToString(decoded) != hex.EncodeToString(v) {
				panic("reference roundtrip")
			}
			fmt.Printf("%s|%x|%s\n", m.name, v, encoded)
		}
	}
}
