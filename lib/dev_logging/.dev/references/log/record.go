// Optional independent reference for the typed record and severity filter.
// Only Go's standard library; reads synthetic Legacy output from stdin.
package main

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"os"
	"strconv"
	"strings"
)

type Field struct {
	Name  string
	Value any
}
type Event struct {
	Level, Target, Message string
	Fields                 []Field
}

func main() {
	scanner := bufio.NewScanner(os.Stdin)
	if !scanner.Scan() {
		panic("missing JSON event")
	}
	dec := json.NewDecoder(strings.NewReader(scanner.Text()))
	dec.UseNumber()
	var event Event
	if err := dec.Decode(&event); err != nil {
		panic(err)
	}
	var extra any
	if dec.Decode(&extra) != io.EOF {
		panic("extra JSON")
	}
	if event.Level != "INFO" || event.Target != "worker" || event.Message != "Bereit" ||
		len(event.Fields) != 4 ||
		event.Fields[0] != (Field{"task", "demo"}) ||
		event.Fields[1] != (Field{"count", json.Number("2")}) ||
		event.Fields[2] != (Field{"ready", true}) ||
		event.Fields[3] != (Field{"access_token", "[REDACTED]"}) {
		panic("unexpected event")
	}
	if !scanner.Scan() || scanner.Text() != "Ok(Filtered)" {
		panic("filter output")
	}
	levels := []slog.Level{-8, slog.LevelDebug, slog.LevelInfo, slog.LevelWarn, slog.LevelError}
	for _, min := range levels {
		handler := slog.NewJSONHandler(io.Discard, &slog.HandlerOptions{Level: min})
		for _, level := range levels {
			if !scanner.Scan() || scanner.Text() != strconv.FormatBool(handler.Enabled(context.Background(), level)) {
				panic("threshold mismatch")
			}
		}
	}
	if scanner.Scan() || scanner.Err() != nil {
		panic("unexpected output")
	}
	fmt.Println("typed JSON values; context order; redacted marker; 25 slog threshold comparisons")
}
