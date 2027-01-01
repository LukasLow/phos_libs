// Optional Go reference for the same field inputs and partial-consumption protocol.
package main

import (
	"bytes"
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

func sample(s string, verify bool) int {
	if verify {
		os.Stdout.WriteString(s)
		os.Stdout.WriteString("\n")
	}
	if s == "" {
		return 0
	}
	return len(s) + int(s[0]) + int(s[len(s)-1])
}

// Go io.Writer would require a non-nil error on a short write.
type sink struct {
	verify bool
	total  int
	data   []byte
}

func (c *sink) accept(rest string) int {
	n := min(3, len(rest))
	if c.verify {
		c.data = append(c.data, rest[:n]...)
	}
	c.total += n
	return n
}

func (c *sink) send(s string) int {
	offset := 0
	for offset < len(s) {
		offset += c.accept(s[offset:])
	}
	if c.verify {
		fmt.Printf("%s %d\n", c.data, offset)
		c.data = c.data[:0]
	}
	return offset
}

// Legacy omits '+' and leading zeroes in the exponent.
func scientific(x float64) string {
	var buf [32]byte
	digits := strconv.AppendFloat(buf[:0], x, 'e', 3, 64)
	pos := bytes.IndexByte(digits, 'e') + 1
	exponent, err := strconv.Atoi(string(digits[pos:]))
	if err != nil {
		panic(err)
	}
	return string(strconv.AppendInt(digits[:pos], int64(exponent), 10))
}

func main() {
	mode, action := os.Args[1], os.Args[3]
	runs, err := strconv.Atoi(os.Args[2])
	if err != nil {
		panic(err)
	}
	verify := action == "verify"
	width, s := 0, ""
	var fields []string
	switch mode {
	case "quote", "writer":
		s = "Ä😀Berlin\n"
	case "writer-only":
		fields = make([]string, runs)
		for i := range fields {
			fields[i] = strings.Clone("\"Ä😀Berlin\\n\"")
		}
	case "plain":
		s = "status=ok latency=18ms"
	case "plain-long":
		s = strings.Repeat("request accepted", 1024)
	case "utf8-long", "writer-long":
		s = strings.Repeat("Ä😀Berlin", 1024)
	case "escaped":
		s = strings.Repeat("a\\b\n", 1024)
	case "text":
		s = "é😀Berlin"
		width = 24
	case "large":
		s = strings.Repeat("Ä", 32768)
		width = 32769
	}

	var start, end runtime.MemStats
	received := sink{verify: verify}
	total := 0
	if action == "count" {
		runtime.ReadMemStats(&start)
	}
	var begin time.Time
	if action == "time" {
		begin = time.Now()
	}
	switch mode {
	case "quote", "writer", "plain", "plain-long", "utf8-long", "writer-long", "escaped":
		for range runs {
			value := strconv.Quote(s)
			total += sample(value, verify)
			if mode == "writer" || mode == "writer-long" {
				total += received.send(value)
			}
		}
	case "writer-only":
		for range runs {
			last := len(fields) - 1
			total += received.send(fields[last])
			fields = fields[:last]
		}
	case "integer":
		for i := range runs {
			total += sample(fmt.Sprintf("%+067b", int64(-9223372036854775807)+int64(i)), verify)
		}
	case "float", "short", "scientific":
		fraction := 0.125
		if mode == "short" {
			fraction = 0.1
		}
		for i := range runs {
			x := float64(i) + fraction
			switch mode {
			case "float":
				total += sample(strconv.FormatFloat(x, 'f', 3, 64), verify)
			case "short":
				total += sample(strconv.FormatFloat(x, 'g', -1, 64), verify)
			case "scientific":
				total += sample(scientific(x), verify)
			}
		}
	case "graphemes":
		// Known clusters of this fixture only. No timing comparison.
		if !verify {
			panic("no equivalent Go segmenter")
		}
		for range runs {
			total += sample(".é🇩🇪👩🏽‍💻..", true)
		}
	case "empty", "text", "large":
		for range runs {
			total += sample(fmt.Sprintf("%*s", width, s), verify)
		}
	default:
		panic(mode)
	}
	if action == "count" {
		runtime.ReadMemStats(&end)
		fmt.Fprintln(os.Stderr, end.Mallocs-start.Mallocs, end.TotalAlloc-start.TotalAlloc)
	} else if action == "time" {
		fmt.Fprintln(os.Stderr, time.Since(begin).Nanoseconds())
	}
	fmt.Println(total + received.total)
}
