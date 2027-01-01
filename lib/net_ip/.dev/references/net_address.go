// go run net_address.go net_address_cases.txt
package main

import (
	"bufio"
	"fmt"
	"net/netip"
	"os"
	"strconv"
	"strings"
)

func main() {
	source, err := os.Open(os.Args[1])
	if err != nil {
		panic(err)
	}
	defer source.Close()
	scanner := bufio.NewScanner(source)
	for scanner.Scan() {
		addr, err := netip.ParseAddr(scanner.Text())
		// Shared pure-address contract excludes scopes.
		if err != nil || addr.Zone() != "" {
			fmt.Println("invalid")
			continue
		}
		fmt.Println(addr.String())
		bytes := make([]string, 0, 16)
		for _, item := range addr.AsSlice() {
			bytes = append(bytes, strconv.Itoa(int(item)))
		}
		fmt.Printf("[%s]\n", strings.Join(bytes, ", "))
		mapped := addr.Is4In6()
		// Legacy's classification is of the actual family bits, not Go's
		// projected IsPrivate/IsLoopback/etc for mapped addresses.
		if mapped {
			fmt.Println("false false false false false true")
		} else {
			fmt.Println(addr.IsUnspecified(), addr.IsLoopback(), addr.IsPrivate(), addr.IsLinkLocalUnicast(), addr.IsMulticast(), false)
		}
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
}
