package main

import (
	"fmt"
	"hash/crc32"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

var sink uint32

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		panic(err)
	}
	reps, err := strconv.ParseUint(os.Args[2], 10, 64)
	if err != nil {
		panic(err)
	}
	expected := crc32.ChecksumIEEE(data)
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	start := time.Now()
	for i := uint64(0); i < reps; i++ {
		sink = crc32.ChecksumIEEE(data)
	}
	elapsed := time.Since(start)
	runtime.ReadMemStats(&after)
	if sink != expected {
		panic("CRC changed")
	}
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
	fmt.Printf("%d\t%d\t%d\t%d\t%d\t%d\n", expected, reps, elapsed.Nanoseconds(), after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, hwm)
}
