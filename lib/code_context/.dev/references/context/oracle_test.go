// Run with go test oracle_test.go in this directory to regenerate oracle.txt.
package main

import (
	"bytes"
	"context"
	"fmt"
	"os"
	"testing"
	"testing/synctest"
	"time"
)

type oracleKey string

func TestOracle(t *testing.T) {
	var out bytes.Buffer
	synctest.Test(t, func(t *testing.T) {
		start := time.Now()
		root, stop := context.WithDeadline(context.Background(), start.Add(110*time.Nanosecond))
		defer stop()
		parent := context.WithValue(root, oracleKey("job"), "original")
		for _, ticks := range []int{0, 1, 53, 109, 110, 111, 800} {
			child, cancel := context.WithDeadline(parent, start.Add(time.Duration(ticks)))
			limit, ok := child.Deadline()
			if !ok {
				t.Fatal("missing deadline")
			}
			fmt.Fprintln(&out, limit.Sub(start).Nanoseconds(), child.Err() == context.DeadlineExceeded)
			cancel()
		}
		ctx, quit := context.WithCancel(parent)
		child := context.WithValue(ctx, oracleKey("job"), "α")
		grandchild := context.WithValue(child, oracleKey("empty"), "")
		sibling, done := context.WithCancel(parent)
		defer done()
		fmt.Fprintln(&out, parent.Value(oracleKey("job")), grandchild.Value(oracleKey("job")), sibling.Value(oracleKey("job")), grandchild.Value(oracleKey("empty")) == "", sibling.Value(oracleKey("empty")) == nil)
		for _, cancel := range []context.CancelFunc{func() {}, quit, quit, stop} {
			cancel()
			later, cleanup := context.WithCancel(child)
			fmt.Fprintln(&out, parent.Err() != nil, child.Err() != nil, grandchild.Err() != nil, sibling.Err() != nil, later.Err() != nil)
			cleanup()
		}
		fresh, finish := context.WithCancel(context.Background())
		defer finish()
		fmt.Fprintln(&out, fresh.Err() != nil)
	})
	if err := os.WriteFile("oracle.txt", out.Bytes(), 0644); err != nil {
		t.Fatal(err)
	}
}
