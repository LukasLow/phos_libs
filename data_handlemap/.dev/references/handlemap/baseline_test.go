package main

import (
	"math"
	"testing"
)

func TestChecksumOverflow(t *testing.T) {
	if addWord(math.MaxUint64-1, 1) != math.MaxUint64 ||
		addInt(math.MaxInt64-1, 1) != math.MaxInt64 || addInt(math.MinInt64, 1) != math.MinInt64+1 {
		t.Fatal("wrong sum at boundary")
	}
	for name, f := range map[string]func(){
		"unsigned": func() { addWord(math.MaxUint64, 1) },
		"positive": func() { addInt(math.MaxInt64, 1) },
		"negative": func() { addInt(math.MinInt64, -1) },
	} {
		t.Run(name, func(t *testing.T) {
			defer func() {
				if recover() == nil {
					t.Error("overflow accepted")
				}
			}()
			f()
		})
	}
}

func TestValidationAndRetirement(t *testing.T) {
	m := table{head: -1}
	miss := func(key uint64) {
		t.Helper()
		count, head := m.count, m.head
		i, g := unpack(key)
		if m.check(int64(i), int64(g)) || m.valid(key) || m.get(key) != -1 || m.remove(key) != -1 ||
			m.count != count || m.head != head {
			t.Fatalf("invalid key %#x accepted or changed state", key)
		}
	}
	first := m.insert(7)
	miss(0)
	miss(0x1ffffffff)
	if first != 0x100000000 || m.remove(first) != 7 {
		t.Fatal("initial slot")
	}
	miss(first)
	miss(0x200000000) // correct generation, vacant
	second := m.insert(8)
	miss(first)
	if second != 0x200000000 || m.get(second) != 8 {
		t.Fatal("reuse")
	}

	// Match the U64 fixture in the Dev/Prod integration test.
	m.slots[0].generation = math.MaxUint32 - 1
	if m.remove(0xfffffffe00000000) != 8 {
		t.Fatal("penultimate generation")
	}
	last := m.insert(9)
	if last != 0xffffffff00000000 || m.remove(last) != 9 {
		t.Fatal("last generation")
	}
	miss(last)
	if m.insert(10) != 0x100000001 {
		t.Fatal("retired slot reused")
	}
	miss(first)
	miss(second)
	miss(last)
}
