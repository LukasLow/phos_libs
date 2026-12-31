package main

import (
	"fmt"
	"net"
	"net/netip"
	"strconv"
)

func main() {
	for _, text := range []string{"0.0.0.0:0", "127.0.0.1:1", "255.255.255.255:65535", "[::]:0", "[::1]:65535", "[2001:0DB8:0:0:1:0:0:1]:443", "[::ffff:192.0.2.1]:80", "[fe80::1%12]:443", "[FE80:0:0:0:0:0:0:1%eth0]:00080", "[fe80::1%en0.100]:22", "[::ffff:192.0.2.1%zone_1]:0", "192.0.2.1:00000", "example.test:443", ":0", "[fe80::1%]:80", "[::1]:65536", "::1:80", "[1::2::3]:80"} {
		address, err := netip.ParseAddrPort(text)
		if err != nil {
			fmt.Printf("invalid %s\n", text)
		} else {
			fmt.Printf("%s -> %s\n", text, address.String())
		}
	}
	for _, text := range []string{"example.test:443", "EXAMPLE.test.:00080", "localhost:0", ":65535", "[2001:DB8::1]:80", "[fe80::1%eth0]:9"} {
		host, port, err := net.SplitHostPort(text)
		if err != nil {
			panic(err)
		}
		numeric, err := strconv.ParseUint(port, 10, 16)
		if err != nil {
			panic(err)
		}
		fmt.Println(net.JoinHostPort(host, strconv.FormatUint(numeric, 10)))
	}
}
