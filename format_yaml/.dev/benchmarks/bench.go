package main

import (
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"runtime"
	"strconv"
	"time"

	"go.yaml.in/yaml/v3"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}

var sink any
var output []byte

func measure(name string, rounds int, run func(), check func()) {
	run()
	check()
	runtime.GC()
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	start := time.Now()
	for i := 0; i < rounds; i++ {
		run()
	}
	elapsed := time.Since(start)
	runtime.ReadMemStats(&after)
	check()
	fmt.Printf("%s,%d,%d,%d\n", name, elapsed.Nanoseconds()/int64(rounds), (after.Mallocs-before.Mallocs)/uint64(rounds), (after.TotalAlloc-before.TotalAlloc)/uint64(rounds))
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	must(err)
	canonical, err := os.ReadFile(os.Args[2])
	must(err)
	rounds, err := strconv.Atoi(os.Args[3])
	must(err)
	decode, encode := yaml.Unmarshal, yaml.Marshal
	compact := os.Args[4] == "json"
	if compact {
		decode, encode = json.Unmarshal, json.Marshal
	}
	verify := func(v any) {
		raw, err := json.Marshal(v)
		must(err)
		if string(raw) != string(canonical) {
			panic("canonical content mismatch")
		}
	}
	measure("parse", rounds, func() {
		var fresh any
		must(decode(data, &fresh))
		sink = fresh
	}, func() { verify(sink) })
	source := sink
	measure("encode", rounds, func() { var err error; output, err = encode(source); must(err) }, func() {
		var got any
		must(decode(output, &got))
		if !reflect.DeepEqual(got, source) {
			panic("changed tree")
		}
		verify(got)
		if compact && string(output) != string(canonical) {
			panic("wrong bytes")
		}
	})
	must(os.WriteFile(os.Args[5], output, 0600))
}
