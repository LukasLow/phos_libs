package main

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"net/textproto"
	"os"
	"strings"
)

func main() {
	reader := textproto.NewReader(bufio.NewReader(os.Stdin))
	fields, err := reader.ReadMIMEHeader()
	if err != nil {
		panic(err)
	}
	result := make(map[string][]string)
	for name, values := range fields {
		for _, value := range values {
			key := strings.ToLower(name)
			result[key] = append(result[key], hex.EncodeToString([]byte(value)))
		}
	}
	if err := json.NewEncoder(os.Stdout).Encode(result); err != nil {
		panic(err)
	}
}
