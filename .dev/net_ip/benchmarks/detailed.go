// Standalone Go standard-library comparison for the common numeric/lexical
// corpus, not a Legacy build dependency. See README for intentional differences.
package main

import (
	"encoding/binary"
	"fmt"
	"net"
	"net/netip"
	"runtime"
	"strconv"
	"strings"
	"time"
)

var sink uint64

func digest(addr netip.Addr) uint64 {
	if addr.Is4() {
		v := addr.As4()
		return 4 + uint64(v[0]) + uint64(v[3])
	}
	v := addr.As16()
	return 16 + uint64(binary.BigEndian.Uint16(v[:2])) + uint64(binary.BigEndian.Uint16(v[14:]))
}

func run(name string, count, reps int, operation func(int) uint64) {
	runtime.GC()
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	start := time.Now()
	total := uint64(0)
	for r := 0; r < reps; r++ {
		for i := 0; i < count; i++ {
			total += operation(i)
		}
	}
	elapsed := time.Since(start)
	runtime.ReadMemStats(&after)
	sink = total
	fmt.Printf("%s,%d,%d,%d,%d,%d,%d\n", name, reps, count, elapsed.Nanoseconds(), after.Mallocs-before.Mallocs, after.TotalAlloc-before.TotalAlloc, total)
}

func mustAddr(s string) netip.Addr {
	v, e := netip.ParseAddr(s)
	if e != nil {
		panic(e)
	}
	return v
}
func mustEndpoint(s string) netip.AddrPort {
	v, e := netip.ParseAddrPort(s)
	if e != nil {
		panic(e)
	}
	return v
}
func split(s string) (string, uint64) {
	h, p, e := net.SplitHostPort(s)
	if e != nil {
		panic(e)
	}
	n, e := strconv.ParseUint(p, 10, 16)
	if e != nil {
		panic(e)
	}
	return h, n
}

func main() {
	runtime.GOMAXPROCS(1)
	input := []string{"192.0.2.1", "255.255.255.255", "::", "2001:0db8:0:0:1:0:0:1", "::ffff:192.0.2.1", "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"}
	canonical := []string{"192.0.2.1", "255.255.255.255", "::", "2001:db8::1:0:0:1", "::ffff:192.0.2.1", "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"}
	addresses := make([]netip.Addr, len(input))
	for i, s := range input {
		addresses[i] = mustAddr(s)
		if addresses[i].String() != canonical[i] {
			panic(s)
		}
	}
	run("go-parse", 6, 50000, func(i int) uint64 { return digest(mustAddr(input[i])) })
	run("go-format", 6, 50000, func(i int) uint64 { return uint64(len(addresses[i].String())) })
	buffer := make([]byte, 0, 39)
	run("go-append", 6, 50000, func(i int) uint64 { buffer = addresses[i].AppendTo(buffer[:0]); return uint64(len(buffer)) })
	for i, s := range input {
		run(fmt.Sprintf("go-parse-%d", i), 1, 300000, func(_ int) uint64 { return digest(mustAddr(s)) })
	}
	// All three reject these numeric inputs.
	bad := []string{"01.2.3.4", "1.2.3.256", "1::2::3", "12345::1", "::ffff:256.1.1.1", ""}
	for _, s := range bad {
		if _, e := netip.ParseAddr(s); e == nil {
			panic(s)
		}
	}
	run("go-invalid", len(bad), 50000, func(i int) uint64 {
		if _, e := netip.ParseAddr(bad[i]); e != nil {
			return 1
		}
		return 0
	})
	endpoints := []string{"192.0.2.1:0", "255.255.255.255:65535", "[::]:0", "[2001:0db8:0:0:1:0:0:1]:443", "[::ffff:192.0.2.1]:80", "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff]:65535"}
	ep := make([]netip.AddrPort, len(endpoints))
	for i, s := range endpoints {
		ep[i] = mustEndpoint(s)
		if ep[i].String() != net.JoinHostPort(canonical[i], strconv.Itoa(int(ep[i].Port()))) {
			panic(s)
		}
	}
	run("go-endpoint-parse", 6, 50000, func(i int) uint64 { a := mustEndpoint(endpoints[i]); return digest(a.Addr()) + uint64(a.Port()) })
	run("go-endpoint-format", 6, 50000, func(i int) uint64 { return uint64(len(ep[i].String())) })
	badEp := []string{"1.2.3.4:65536", "[::1]:-1", "::1:80", "[1::2::3]:80", "example.test:80", "[::1]80"}
	for _, s := range badEp {
		if _, e := netip.ParseAddrPort(s); e == nil {
			panic(s)
		}
	}
	run("go-endpoint-invalid", 6, 50000, func(i int) uint64 {
		if _, e := netip.ParseAddrPort(badEp[i]); e != nil {
			return 1
		}
		return 0
	})
	lexical := []string{"example.test:443", "EXAMPLE.test.:00080", "localhost:0", ":65535", "[2001:DB8::1]:80", "[fe80::1%eth0]:9"}
	normalized := []string{"example.test:443", "EXAMPLE.test.:80", "localhost:0", ":65535", "[2001:DB8::1]:80", "[fe80::1%eth0]:9"}
	hosts := make([]string, 6)
	ports := make([]uint64, 6)
	for i, s := range lexical {
		hosts[i], ports[i] = split(s)
		if net.JoinHostPort(hosts[i], strconv.FormatUint(ports[i], 10)) != normalized[i] {
			panic(s)
		}
	}
	run("go-split-host-port", 6, 50000, func(i int) uint64 { h, p := split(lexical[i]); return uint64(len(h)) + p })
	run("go-join-host-port", 6, 50000, func(i int) uint64 { return uint64(len(net.JoinHostPort(hosts[i], strconv.FormatUint(ports[i], 10)))) })

	badSplit := []string{"", "localhost", "a:", "[::1]", "a:65536", "[::1]:x"}
	run("go-split-invalid", 6, 50000, func(i int) uint64 {
		_, p, err := net.SplitHostPort(badSplit[i])
		if err == nil {
			_, err = strconv.ParseUint(p, 10, 16)
		}
		if err == nil {
			panic(badSplit[i])
		}
		return 1
	})
	scoped := []string{"[fe80::1%en0]:0", "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff%" + strings.Repeat("x", 64) + "]:65535"}
	parsed := []netip.AddrPort{mustEndpoint(scoped[0]), mustEndpoint(scoped[1])}
	for i, s := range scoped {
		if parsed[i].String() != s {
			panic(s)
		}
	}
	run("go-zone-parse", 2, 150000, func(i int) uint64 {
		a := mustEndpoint(scoped[i])
		return digest(a.Addr()) + uint64(a.Port()) + uint64(len(a.Addr().Zone()))
	})
	run("go-zone-format", 2, 150000, func(i int) uint64 { return uint64(len(parsed[i].String())) })
}
