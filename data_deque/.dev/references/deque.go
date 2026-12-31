// Independent linked-list oracle. Run explicitly to refresh deque.expected.
package main

import (
	"container/list"
	"fmt"
	"math"
	"math/big"
	"strings"
)

func remove(q *list.List, e *list.Element) int {
	if e == nil {
		return -1
	}
	return q.Remove(e).(int)
}

func show(value int) string {
	if value == -1 {
		return "None"
	}
	return fmt.Sprintf("Some(%d)", value)
}

func exercise(limit int) {
	q := list.New()
	fmt.Println(limit, q.Len(), "None None")
	for i := 0; i < limit; i++ {
		q.PushBack(i)
	}
	// All non-negative bounds are full. Negative bounds also reject both values.
	fmt.Println("Some(-1) Some(-2)")
	total := 0
	for i := 0; i < 513; i++ {
		total += (i + 1) * remove(q, q.Front())
		if q.Len() < limit {
			q.PushBack(i + 100)
		}
	}
	for i := 0; i < 259; i++ {
		total += (i + 1) * remove(q, q.Back())
		if q.Len() < limit {
			q.PushFront(i + 1000)
		}
	}
	fmt.Println(total, q.Len())
	for _, step := range []int64{math.MinInt64, math.MaxInt64, -33, 2, 0, int64(limit), -1} {
		if q.Len() > 0 {
			right := new(big.Int).Mod(big.NewInt(step), big.NewInt(int64(q.Len()))).Int64()
			for ; right > 0; right-- {
				q.MoveToFront(q.Back())
			}
		}
		var values []string
		for e := q.Front(); e != nil; e = e.Next() {
			values = append(values, fmt.Sprint(e.Value))
		}
		fmt.Println("[" + strings.Join(values, ", ") + "]")
	}
	for q.Len() > 0 {
		fmt.Println(show(remove(q, q.Front())), show(remove(q, q.Back())))
	}
	fmt.Println("None None")
}

func main() {
	for _, limit := range []int{-1, 0, 1, 2, 5, 16, 31} {
		exercise(limit)
	}
	q := list.New()
	for i := 0; i < 1025; i++ {
		q.PushFront(i)
	}
	for step := 0; step < 512; step++ {
		first, last := remove(q, q.Back()), remove(q, q.Front())
		if first != step || last != 1024-step {
			panic("alternating removal order")
		}
	}
	fmt.Println(show(remove(q, q.Front())), show(remove(q, q.Back())))
}
