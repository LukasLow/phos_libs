# math:rational versus Go math/big.Rat

Reproduce from `legacy/` with Go 1.21+ and the project toolchain.
Go is optional and is never called by the library or test suite.

```sh
mkdir -p target
cargo run --locked -- build benchmarks/rational/main.hl -p prod -o target/rational-bench
export GOMAXPROCS=1
go build -o target/rational-go benchmarks/rational/benchmark.go
./target/rational-go ./target/rational-bench
```

The driver runs both executables once to warm up, then alternates launch
order for seven samples each. Every stdout must match the Go reference.
Sorted times include process startup, work and output capture. There is
no machine-specific pass threshold. The empty case measures startup noise.

- No arguments run an empty loop workload with checksum 0.
- One argument runs 100,000 pairs with signed numerators cycling from −100
  to 100 and positive denominators cycling through 1…89 and 1…53. Each
  pair exercises two constructors, all four operations and comparison.
  Checksum 240211177 combines fields from all four results and the order.
- Two arguments run 100,000 large pairs `n/(n-1)` and `(n-1)/n` with
  `n = Int.max - index`. Multiply reciprocals, divide the first by itself
  and compare. Checksum 300000. Products exceed Int before cancellation.

## Sample on 2026-12-29

Apple M1 Max, macOS 27.3.1 arm64, Legacy 0.0.2 Prod (rustc 1.100.1),
Go 1.27.5 default optimization and GC, no CPU pinning. Times in ms are
median [min, max]. Each RSS pair is Legacy / Go in bytes.

| Case | Legacy | Go | Peak RSS |
| --- | ---: | ---: | ---: |
| Empty | 4.15 [3.55, 7.71] | 4.84 [4.47, 7.92] | 1703936 / 3883008 |
| Mixed | 41.61 [40.61, 41.92] | 77.67 [74.30, 79.86] | 1720320 / 9224192 |
| Wide | 12.24 [11.87, 12.66] | 122.72 [117.89, 126.17] | 1720320 / 9420800 |

Peak RSS comes from one separate macOS `/usr/bin/time -l` invocation per
case and executable. Use `./target/rational-bench a b` and
`./target/rational-go --child a b` for wide, drop `b` for mixed and
drop both `a b` for empty. RSS includes runtime overhead. Allocation
counts were not instrumented. Legacy uses two Int fields, fixed-width
temporaries and typed errors. Go reuses six mutable Rat receivers with
arbitrary-precision backing storage. These measurements cover the common
representable range only and give no timing guarantee for other inputs.
