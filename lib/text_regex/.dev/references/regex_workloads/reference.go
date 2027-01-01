// Ordinary local fixtures for the shared fixed-pattern subset only.
package main

import (
	"fmt"
	"os"
	"regexp"
	"strconv"
)

const modulo = 1000000007

var patterns = []string{"café", "[A-C]ä", "^Grün$", "blau|rot"}
var texts = [][2]string{
	{"Ein café am Markt", "Ein Tee am Markt"},
	{"Plan Bäcker", "Plan Döner"},
	{"Grün", "Heute Grün"},
	{"Farbe rot und blau", "Farbe grün"},
}

func fold(value, next int64) int64 {
	return (value*131 + next) % modulo
}

func main() {
	if len(os.Args) != 3 {
		panic("expected mode and rounds")
	}
	mode := os.Args[1]
	rounds, err := strconv.Atoi(os.Args[2])
	if err != nil || rounds <= 0 {
		panic("invalid rounds")
	}
	if mode == "verify" {
		for i, pattern := range patterns {
			compiled := regexp.MustCompile(pattern)
			for _, text := range texts[i] {
				span := compiled.FindStringIndex(text)
				if span == nil {
					fmt.Println(-1, -1)
				} else {
					fmt.Println(span[0], span[1])
				}
			}
		}
		return
	}
	if mode != "compile" && mode != "compile_find" && mode != "reuse_find" {
		panic("unknown mode")
	}
	digest, hits, matches, compiles := int64(0), 0, 0, 0
	var reused [4]*regexp.Regexp
	if mode == "reuse_find" {
		for i, pattern := range patterns {
			reused[i] = regexp.MustCompile(pattern)
			compiles++
		}
	}
	for round := 0; round < rounds; round++ {
		for i, pattern := range patterns {
			for _, text := range texts[i] {
				compiled := reused[i]
				if mode != "reuse_find" {
					compiled = regexp.MustCompile(pattern)
					compiles++
				}
				if mode == "compile" {
					// Public pattern source bytes, not internal token count.
					digest = fold(digest, int64(len(compiled.String())))
					continue
				}
				matches++
				span := compiled.FindStringIndex(text)
				if span == nil {
					digest = fold(fold(digest, 0), 0)
				} else {
					hits++
					digest = fold(fold(digest, int64(span[0]+1)), int64(span[1]+1))
				}
			}
		}
	}
	if mode == "compile" {
		fmt.Println(digest, compiles)
	} else {
		fmt.Println(digest, hits, matches, compiles)
	}
}
