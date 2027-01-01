package main

import (
	"bytes"
	"embed"
	"encoding/binary"
	"fmt"
	"io"
	"io/fs"
	"os"
	"runtime"
	"slices"
	"strings"
	"time"
)

//go:embed data/*
var files embed.FS

func must[T any](v T, err error) T {
	if err != nil {
		panic(err)
	}
	return v
}

func sample[T any](label string, count int, execute func() T, output func(T) []byte) {
	want := output(execute())
	if err := os.WriteFile("go-"+label, want, 0600); err != nil {
		panic(err)
	}
	var result T
	var times [9]int64
	for i := range times {
		start := time.Now()
		for j := 0; j < count; j++ {
			result = execute()
		}
		times[i] = time.Since(start).Nanoseconds() / int64(count)
		if !bytes.Equal(output(result), want) {
			panic(label)
		}
	}
	slices.Sort(times[:])
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	for j := 0; j < count; j++ {
		result = execute()
	}
	runtime.ReadMemStats(&after)
	if !bytes.Equal(output(result), want) {
		panic(label)
	}
	fmt.Printf("%s %d %d [%d..%d] calls=%.2f allocated=%.2f\n", label, count, times[4], times[0], times[8], float64(after.Mallocs-before.Mallocs)/float64(count), float64(after.TotalAlloc-before.TotalAlloc)/float64(count))
}

func identity(data []byte) []byte { return data }

func main() {
	names := []string{"data/empty", "data/help", "data/large"}
	var payloads [][]byte
	for _, path := range names {
		label := strings.TrimPrefix(path, "data/")
		data := must(files.ReadFile(path))
		payloads = append(payloads, data)
		n := 100_000
		if len(data) > 4096 {
			n = 256
		}
		end := len(data)
		begin := max(0, end-64)
		sample("read-"+label, n, func() []byte { return must(files.ReadFile(path)) }, identity)
		sample("range-"+label, 100_000, func() []byte {
			f := must(files.Open(path))
			buf := make([]byte, end-begin)
			got, err := f.(io.ReaderAt).ReadAt(buf, int64(begin))
			if f.Close() != nil || err != nil || got != len(buf) {
				panic(path)
			}
			return buf
		}, identity)
		sample("direct-"+label, n, func() []byte { return bytes.Clone(data) }, identity)
	}
	sample("list", 50_000, func() []string {
		items := must(files.ReadDir("data"))
		result := make([]string, len(items))
		for i, entry := range items {
			result[i] = entry.Name()
		}
		return result
	}, func(names []string) []byte { return []byte(strings.Join(names, "\n")) })
	type metadata struct {
		name      string
		size      int64
		directory bool
		media     string
	}
	sample("stat", 100_000, func() metadata {
		info := must(fs.Stat(files, "data/large"))
		return metadata{"data/" + info.Name(), info.Size(), info.IsDir(), "bin"}
	}, func(m metadata) []byte { return fmt.Appendf(nil, "%s %d %t %s", m.name, m.size, m.directory, m.media) })
	sample("write", 256, func() []byte {
		size := 12
		for i, name := range names {
			size += 24 + len(name) + 3 + len(payloads[i])
		}
		buf := make([]byte, 0, size)
		buf = append(buf, "HEM1"...)
		buf = binary.LittleEndian.AppendUint64(buf, uint64(len(names)))
		for i, name := range names {
			for _, field := range [][]byte{[]byte(name), []byte("bin"), payloads[i]} {
				buf = binary.LittleEndian.AppendUint64(buf, uint64(len(field)))
				buf = append(buf, field...)
			}
		}
		return buf
	}, identity)
}
