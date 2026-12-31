// Independent encoding/csv reference. No Go dependency in Legacy or its tests.
package main

import (
	"bytes"
	"encoding/csv"
	"fmt"
	"io"
	"runtime"
	"slices"
	"strconv"
	"strings"
	"time"
)

func measure(label string, count int, run func()) {
	for range 3 {
		run()
	}
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	for range count {
		run()
	}
	runtime.ReadMemStats(&after)
	fmt.Printf("%s allocations=%d bytes=%d\n", label, (after.Mallocs-before.Mallocs)/uint64(count), (after.TotalAlloc-before.TotalAlloc)/uint64(count))
	samples := make([]int64, 9)
	for i := range samples {
		start := time.Now()
		for range count {
			run()
		}
		samples[i] = time.Since(start).Nanoseconds() / int64(count)
	}
	slices.Sort(samples)
	fmt.Println(label, "ns", samples[0], samples[4], samples[8])
}

var converted []any

func main() {
	for _, item := range [][3]int{{0, 1, 1000}, {256, 1, 10}, {1, 8192, 2}} {
		n, repeat, count := item[0], item[1], item[2]
		field := strings.Repeat("é🙂,\"a\n", repeat)
		row := []string{"alpha", field, "42", "true"}
		rows := make([][]string, n)
		for i := range rows {
			rows[i] = slices.Clone(row)
		}
		wire := strings.Repeat("alpha,\""+strings.ReplaceAll(field, "\"", "\"\"")+"\",42,true\n", n)
		fmt.Println("rows", n, "bytes", len(wire))
		reader := func() *csv.Reader {
			r := csv.NewReader(strings.NewReader(wire))
			r.FieldsPerRecord = 4
			return r
		}
		measure("read_all", count, func() {
			out, err := reader().ReadAll()
			if err != nil || len(out) != n {
				panic("read")
			}
			for _, r := range out {
				if !slices.Equal(r, row) {
					panic("fields")
				}
			}
		})
		measure("write_all", count, func() {
			var out bytes.Buffer
			if csv.NewWriter(&out).WriteAll(rows) != nil || !bytes.Equal(out.Bytes(), []byte(wire)) {
				panic("write")
			}
		})
		measure("read_stream", count, func() {
			r := reader()
			r.ReuseRecord = true
			for range n {
				record, err := r.Read()
				if err != nil || !slices.Equal(row, record) {
					panic("record")
				}
			}
			if _, err := r.Read(); err != io.EOF {
				panic("EOF")
			}
		})
		var dest bytes.Buffer
		w := csv.NewWriter(&dest)
		measure("write_stream", count, func() {
			dest.Reset()
			for _, record := range rows {
				if w.Write(record) != nil {
					panic("row")
				}
			}
			w.Flush()
			if w.Error() != nil || !bytes.Equal(dest.Bytes(), []byte(wire)) {
				panic("stream")
			}
		})
		if n > 0 {
			measure("convert_row", count, func() {
				for range n {
					num, err := strconv.ParseInt(row[2], 10, 64)
					if err != nil || (row[3] != "true" && row[3] != "false") {
						panic("type")
					}
					converted = []any{strings.Clone(row[0]), strings.Clone(row[1]), num, row[3] == "true"}
					if converted[0] != "alpha" || converted[1] != field || converted[2] != int64(42) || converted[3] != true {
						panic("convert")
					}
				}
			})
		}
	}
}
