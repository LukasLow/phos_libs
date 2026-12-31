// Independent stdlib reference for the exact-token number corpus.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"
)

func main() {
	f, err := os.Open("../references/json_numbers.tsv")
	if err != nil {
		panic(err)
	}
	defer f.Close()
	scanner := bufio.NewScanner(f)
	count := 0
	for scanner.Scan() {
		expected, token, ok := strings.Cut(strings.TrimSuffix(scanner.Text(), "\t."), "\t")
		if !ok {
			panic("bad fixture")
		}
		d := json.NewDecoder(strings.NewReader(token))
		d.UseNumber()
		var value, tail any
		first := d.Decode(&value)
		second := d.Decode(&tail)
		n, numeric := value.(json.Number)
		valid := first == nil && second == io.EOF && numeric && n.String() == token
		if valid != (expected == "Ok(())") {
			panic(fmt.Sprintf("case %d: %q, valid=%v", count, token, valid))
		}
		count++
	}
	if err := scanner.Err(); err != nil {
		panic(err)
	}
	fmt.Printf("%d exact JSON number-token cases matched Go encoding/json\n", count)
}
