// Independent Go netip validation of the frozen Python address-reference rows.
// This compares numeric bytes, not DNS lookup or actual routing.
package main

import (
	"bufio"
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"net/netip"
	"os"
	"strconv"
	"strings"
)

func in(a netip.Addr, p ...string) bool {
	for _, s := range p {
		if netip.MustParsePrefix(s).Contains(a) {
			return true
		}
	}
	return false
}
func reverse(a netip.Addr) string {
	if a.Is4() {
		v := a.As4()
		return fmt.Sprintf("%d.%d.%d.%d.in-addr.arpa", v[3], v[2], v[1], v[0])
	}
	raw := a.As16()
	digits := hex.EncodeToString(raw[:])
	var out strings.Builder
	for i := len(digits) - 1; i >= 0; i-- {
		out.WriteByte(digits[i])
		out.WriteByte('.')
	}
	out.WriteString("ip6.arpa")
	return out.String()
}
func main() {
	if len(os.Args) != 2 {
		panic("usage: net_special.go net_special.psv")
	}
	f, e := os.Open(os.Args[1])
	if e != nil {
		panic(e)
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	count := 0
	for sc.Scan() {
		fields := strings.Split(sc.Text(), "|")
		if len(fields) != 7 {
			panic(sc.Text())
		}
		a := netip.MustParseAddr(fields[0])
		family := "6"
		if a.Is4() {
			family = "4"
		}
		if family != fields[1] || reverse(a) != fields[2] {
			panic(sc.Text())
		}
		flags := []bool{in(a, "192.0.2.0/24", "198.51.100.0/24", "203.0.113.0/24", "2001:db8::/32", "3fff::/20"), in(a, "198.18.0.0/15", "2001:2::/48"), in(a, "100.64.0.0/10"), a == netip.MustParseAddr("255.255.255.255"), in(a, "240.0.0.0/4"), in(a, "fec0::/10"), in(a, "2002::/16"), in(a, "2001::/32")}
		parts := make([]string, len(flags))
		for i, flag := range flags {
			parts[i] = strconv.FormatBool(flag)
		}
		if strings.Join(parts, " ") != fields[3] {
			panic(sc.Text())
		}
		six, teredo, scope := "none", "none", "none"
		if a.Is6() {
			b := a.As16()
			if flags[6] {
				six = netip.AddrFrom4([4]byte{b[2], b[3], b[4], b[5]}).String()
			}
			if flags[7] {
				server := netip.AddrFrom4([4]byte{b[4], b[5], b[6], b[7]})
				client := netip.AddrFrom4([4]byte{^b[12], ^b[13], ^b[14], ^b[15]})
				teredo = fmt.Sprintf("%s %s %d %d", server, client, binary.BigEndian.Uint16(b[8:10]), ^binary.BigEndian.Uint16(b[10:12]))
			}
			if a.IsMulticast() {
				scope = strconv.Itoa(int(b[1] & 15))
			}
		}
		if six != fields[4] || teredo != fields[5] || scope != fields[6] {
			panic(sc.Text())
		}
		count++
	}
	if e = sc.Err(); e != nil {
		panic(e)
	}
	for _, pair := range [][2]string{{"fe80::1%EN0", "fe80::1%en0"}, {"fe80::1", "fe80::1%en0"}, {"fe80::1%z", "fe80::2%a"}, {"255.255.255.255", "::"}} {
		if netip.MustParseAddr(pair[0]).Compare(netip.MustParseAddr(pair[1])) >= 0 {
			panic(pair)
		}
	}
	fmt.Printf("Go matched %d frozen Python rows and scoped-order samples\n", count)
}
