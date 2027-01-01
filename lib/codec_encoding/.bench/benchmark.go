package main

import (
	"bufio"
	"bytes"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

var sinkLength int
var encoding = base64.StdEncoding.Strict()

func read(path string) []byte {
	data, err := os.ReadFile(path)
	if err != nil {
		panic(err)
	}
	return data
}
func cases(path string) {
	file, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer file.Close()
	scanner := bufio.NewScanner(file)
	for scanner.Scan() {
		fields := strings.SplitN(scanner.Text(), ",", 2)
		raw, err := hex.DecodeString(fields[1])
		if err != nil {
			panic(err)
		}
		result, err := encoding.DecodeString(string(raw))
		if err != nil {
			fmt.Printf("%s\terr\t%x\n", fields[0], result)
		} else {
			fmt.Printf("%s\tok\t%x\n", fields[0], result)
		}
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
}
func main() {
	direction := os.Args[1]
	if direction == "cases" {
		cases(os.Args[2])
		return
	}
	if direction == "reference" {
		if _, err := os.Stdout.WriteString(encoding.EncodeToString(read(os.Args[2]))); err != nil {
			panic(err)
		}
		return
	}
	data := read(os.Args[2])
	text := string(read(os.Args[3]))
	reps, err := strconv.ParseUint(os.Args[4], 10, 64)
	if err != nil {
		panic(err)
	}
	if encoding.EncodeToString(data) != text {
		panic("reference encoding mismatch")
	}
	result, err := encoding.DecodeString(text)
	if err != nil || !bytes.Equal(result, data) {
		panic("reference decoding mismatch")
	}
	result = nil
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	start := time.Now()
	if direction == "encode" {
		for i := uint64(0); i < reps; i++ {
			sinkLength = len(encoding.EncodeToString(data))
		}
	} else {
		for i := uint64(0); i < reps; i++ {
			output, err := encoding.DecodeString(text)
			if err != nil {
				panic(err)
			}
			sinkLength = len(output)
		}
	}
	elapsed := time.Since(start)
	runtime.ReadMemStats(&after)
	var hwm uint64
	status, _ := os.ReadFile("/proc/self/status")
	for _, line := range strings.Split(string(status), "\n") {
		if strings.HasPrefix(line, "VmHWM:") {
			fields := strings.Fields(line)
			if len(fields) > 1 {
				hwm, _ = strconv.ParseUint(fields[1], 10, 64)
			}
		}
	}
	fmt.Printf("%d\t%d\t%d\t%d\t-1\t%d\t%d\t-1\t-1\t-1\t-1\t-1\n", reps, elapsed.Nanoseconds(), after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, hwm, sinkLength)
}
