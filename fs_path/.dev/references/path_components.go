// Standalone Go path.Base/path.Ext reference, not a Legacy build dependency.
// Run from the repository root:
// go run path_components.go path_components.txt
package main

import (
	"bufio"
	"fmt"
	"os"
	"path"
	"strings"
)

func main() {
	if len(os.Args) != 2 {
		panic("expected path to shared fixture")
	}
	file, err := os.Open(os.Args[1])
	if err != nil {
		panic(err)
	}
	defer file.Close()
	scanner := bufio.NewScanner(file)
	count := 0
	for scanner.Scan() {
		fields := strings.Split(scanner.Text(), "|")
		if len(fields) != 5 {
			panic("invalid fixture row")
		}
		input := fields[0]
		base, ext := path.Base(input), path.Ext(input)
		if base != fields[3] || ext != fields[4] {
			panic(fmt.Sprintf("%q: got %q %q, want %q %q", input, base, ext, fields[3], fields[4]))
		}
		fmt.Printf("%q\t%q\t%q\n", input, base, ext)
		count++
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
	if count != 31 {
		panic("unexpected fixture count")
	}
	fmt.Printf("%d reference rows passed\n", count)
}
