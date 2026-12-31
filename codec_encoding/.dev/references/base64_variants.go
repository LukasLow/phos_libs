// Independent fixture generator: go run base64_variants.go > base64_variants.psv
package main

import (
	"encoding/base64"
	"encoding/hex"
	"fmt"
)

func main() {
	modes := []struct {
		name  string
		codec *base64.Encoding
	}{
		{"Standard", base64.StdEncoding.Strict()},
		{"StandardRaw", base64.RawStdEncoding.Strict()},
		{"Url", base64.URLEncoding.Strict()},
		{"UrlRaw", base64.RawURLEncoding.Strict()},
	}
	var state uint32 = 0x13b1ace
	cases := [][]byte{nil, {251}, {251, 255}, {251, 255, 255}}
	for n := 0; n <= 64; n++ {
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
