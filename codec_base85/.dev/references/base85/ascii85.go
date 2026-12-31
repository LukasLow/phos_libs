// Optional Go standard-library baseline. Allocate fresh results per call.
package main

import (
	"bytes"
	"encoding/ascii85"
	"fmt"
	"os"
	"runtime"
	"time"
)

func encode(data []byte) string {
	dst := make([]byte, ascii85.MaxEncodedLen(len(data)))
	n := ascii85.Encode(dst, data)
	return string(dst[:n])
}

func checkDecode(encoded string, data []byte) {
	dst := make([]byte, len(data)+4)
	n, read, err := ascii85.Decode(dst, []byte(encoded), true)
	if err != nil || read != len(encoded) || !bytes.Equal(dst[:n], data) {
		panic("mismatch")
	}
}

func measure(repeats int, run func()) {
	for batch := 0; batch < 8; batch++ {
		begin := time.Now()
		for i := 0; i < repeats; i++ {
			run()
		}
		fmt.Println(time.Since(begin).Nanoseconds())
	}
}

func memory(repeats int, run func()) {
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	for i := 0; i < repeats; i++ {
		run()
	}
	runtime.ReadMemStats(&after)
	fmt.Printf("%.2f %.1f\n", float64(after.Mallocs-before.Mallocs)/float64(repeats),
		float64(after.TotalAlloc-before.TotalAlloc)/float64(repeats))
}

func main() {
	data, err := os.ReadFile("input.bin")
	if err != nil {
		panic(err)
	}
	if len(os.Args) == 2 && os.Args[1] == "scan" {
		source, err := os.ReadFile("encoded.bin")
		if err != nil {
			panic(err)
		}
		encoded := string(source)
		decode := func() { checkDecode(encoded, data) }
		repeats := 32
		if len(data) <= 64 {
			repeats = 10000
		}
		measure(repeats, decode)
		memory(repeats, decode)
		return
	}
	repeats := 10000
	if len(data) > 64 {
		repeats = 16
	}
	reference := encode(data)
	fmt.Println(reference)
	enc := func() {
		if encode(data) != reference {
			panic("mismatch")
		}
	}
	dec := func() { checkDecode(reference, data) }
	measure(repeats, enc)
	measure(repeats, dec)
	measure(repeats, func() { checkDecode(encode(data), data) })
	memory(repeats, enc)
	memory(repeats, dec)
}
