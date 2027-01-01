package main

import (
	"context"
	"fmt"
	"runtime"
	"time"
)

type key string
type scope struct {
	context.Context
	limit int64
}

func observe(selected scope, current *scope) (int64, string) {
	if selected.limit != current.limit || current.limit <= 0 || current.Err() != nil {
		panic("check")
	}
	return current.limit, current.Value(key("job")).(string)
}

func bind(current *scope, selected scope, callback func(scope, *scope) (int64, string)) (int64, string) {
	saved := *current
	*current = selected
	defer func() { *current = saved }()
	return callback(selected, current)
}

func chain(stops []context.CancelFunc, polls int) {
	depth := len(stops)
	root, stop := context.WithCancel(context.Background())
	leaf := scope{context.WithValue(root, key("job"), "worker"), 1000}
	for level := 0; level < depth; level++ {
		next, cancel := context.WithCancel(leaf.Context)
		stops[level] = cancel
		leaf = scope{next, min(leaf.limit, 1100-int64(level))}
	}
	for tick := range polls {
		if int64(tick) >= leaf.limit || leaf.Err() != nil {
			panic("early stop")
		}
	}
	var current scope
	ticks, value := bind(&current, leaf, observe)
	if ticks != min(int64(1000), 1101-int64(depth)) || value != "worker" || current.Context != nil {
		panic("binding")
	}
	stop()
	if leaf.Err() != context.Canceled {
		panic("cancellation")
	}
	for i, cancel := range stops {
		cancel()
		stops[i] = nil
	}
}

func main() {
	for _, pair := range [][3]int{{0, 0, 100000}, {8, 0, 20000}, {256, 0, 500}, {8, 32, 20000}} {
		depth, polls, count := pair[0], pair[1], pair[2]
		stops := make([]context.CancelFunc, depth)
		for range 50 {
			chain(stops, polls)
		}
		for range 9 {
			start := time.Now()
			for range count {
				chain(stops, polls)
			}
			fmt.Println("time", depth, polls, float64(time.Since(start).Nanoseconds())/float64(count))
		}
		runtime.GC()
		var before, after runtime.MemStats
		runtime.ReadMemStats(&before)
		for range count {
			chain(stops, polls)
		}
		runtime.ReadMemStats(&after)
		fmt.Println("memory", depth, polls, float64(after.Mallocs-before.Mallocs)/float64(count), float64(after.TotalAlloc-before.TotalAlloc)/float64(count))
	}
}
