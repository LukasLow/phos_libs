// Independent Go net/netip reference. Big integers only for exact mask/count
// arithmetic in the oracle, never Legacy implementation dependencies.
package main

import (
	"bufio"
	"fmt"
	"math/big"
	"net/netip"
	"os"
	"strings"
)

func check(got, want string) {
	if got != want {
		panic(fmt.Sprintf("got %q, want %q", got, want))
	}
}
func addrOf(value *big.Int, bits int) netip.Addr {
	if bits == 32 {
		var b [4]byte
		value.FillBytes(b[:])
		return netip.AddrFrom4(b)
	}
	var b [16]byte
	value.FillBytes(b[:])
	return netip.AddrFrom16(b)
}
func numeric(addr netip.Addr) *big.Int { return new(big.Int).SetBytes(addr.AsSlice()) }
func main() {
	path := "iprange.psv"
	if len(os.Args) > 1 {
		path = os.Args[1]
	}
	file, err := os.Open(path)
	if err != nil {
		panic(err)
	}
	defer file.Close()
	scan := bufio.NewScanner(file)
	count := 0
	for scan.Scan() {
		f := strings.Split(scan.Text(), "|")
		if len(f) != 9 {
			panic("bad fixture")
		}
		p := netip.MustParsePrefix(f[0])
		first := p.Masked().Addr()
		bits := first.BitLen()
		host := bits - p.Bits()
		size := new(big.Int).Lsh(big.NewInt(1), uint(host))
		hostmask := new(big.Int).Sub(new(big.Int).Set(size), big.NewInt(1))
		full := new(big.Int).Sub(new(big.Int).Lsh(big.NewInt(1), uint(bits)), big.NewInt(1))
		mask := new(big.Int).Xor(full, hostmask)
		last := new(big.Int).Or(numeric(first), hostmask)
		check(p.Masked().String(), f[1])
		check(addrOf(mask, bits).String(), f[2])
		check(addrOf(hostmask, bits).String(), f[3])
		check(first.String(), f[4])
		check(addrOf(last, bits).String(), f[5])
		if host == 128 {
			check(f[6], "FullIpv6")
		} else {
			check(size.String(), f[6])
		}
		member := netip.MustParseAddr(f[7])
		outside := netip.MustParseAddr(f[8])
		if !p.Contains(member) || p.Contains(outside) {
			panic("membership")
		}
		if m := numeric(member); m.Cmp(numeric(first)) < 0 || m.Cmp(last) > 0 {
			panic("member outside inclusive range")
		}
		if p.Overlaps(netip.PrefixFrom(outside, outside.BitLen())) {
			panic("outside overlaps")
		}
		count++
	}
	if err := scan.Err(); err != nil {
		panic(err)
	}
	fmt.Printf("Go netip: %d independent prefix/mask/range/membership rows\n", count)
}
