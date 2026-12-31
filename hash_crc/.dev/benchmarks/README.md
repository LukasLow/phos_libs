# CRC-32/ISO-HDLC: Legacy versus Go (2026-12-27)

This is optional, external benchmark tooling. Neither Python nor Go nor the
Rust measurement harness becomes a Legacy standard-library dependency. No
timing assertion is added to the test suite.

## Reproduce

With the Legacy Rust toolchain, Go, Python 3, `size` and
(optionally) `taskset`, from the checkout root:

```sh
before=$(mktemp -d)
git archive 904488c stdlib | tar xf - -C "$before"
(cd legacy && cargo build --locked --offline)
python3 legacy/benchmarks/checksum/run.py \
    --compiler legacy/target/debug/legacy \
    --baseline-stdlib "$before/stdlib" \
    --candidate-stdlib stdlib --samples 7 --target-ms 100 \
    --output /tmp/legacy-crc32-samples.csv
```

On Linux, optionally pass `--cpu N` to pin the benchmark. Use the same compiler for both
stdlib checkouts. The script creates four fresh executables in a temporary
directory:

* **before** runs the previous 16-entry Legacy implementation from `904488c`.
* **portable** calls the internal 256-entry Legacy function directly, even on ARM.
* **dispatch** calls the public API, which detects AArch64 CRC support at runtime.
* **go-reference** uses the Go standard library's `hash/crc32.ChecksumIEEE`.

Each Legacy variant builds an actual `legacy build probe.hl -p prod`
executable from a fresh cache, runs its whole and incremental known-vector
probe (both must yield 3421780262), and links the **exact stdlib rlib
selected by that build** into the external Rust timing/counting harness.
This avoids CLI startup and Legacy input-generation overhead while preserving
the compiled checksum's actual implementation and flags. No stdlib source
is hand-translated or recompiled with alternative Rust optimization flags.
The timing harness itself uses `rustc --edition=2024 -C opt-level=3
-C overflow-checks=yes`; Go uses `go build -trimpath`, GOMAXPROCS=1
and GOGC=off. The deterministic input file for each length is
`((i * 73 + 19) ^ (i >> 8)) & 255`. Both sides read the same bytes,
warm up once outside the timed interval, and use the checksum result
(Rust `black_box`, Go package-level sink). Every sample is independently
checked against Python's `zlib.crc32`. The timer is a monotonic Rust/Go clock.
Input generation/read, warm-up, calibration and output are not included
in the timer. The samples rotate the variant order, targeting 100 ms
each with the options above (at least one full CRC per sample). Every
sample uses the same iteration count for its variant/size; counts may
differ across variants so very fast or slow implementations can be measured.
There is no enforced CPU isolation beyond affinity: host scheduling can vary.

Rust's counting global allocator counts allocation and reallocation
requests in the timed interval (requested bytes, not retained heap size).
Go reports the runtime MemStats deltas over the same interval. Both
record Linux `VmHWM` after measuring: this is **whole-process peak RSS**,
including runtimes and input buffer, not attributable just to CRC, and
may include the small measurement/printing setup. A 0 RSS result means
the Linux counter was unavailable. The raw CSV records every measured
duration, repeat count, independently checked CRC, allocation counts,
allocated bytes, and RSS; the calibration samples are omitted.

## Apple M1 Max, 2026-12-27

Median throughput in MiB/s over seven runs on macOS, rustc 1.100.1,
Go 1.27.5, warm input, no CPU pinning. Every timed variant had zero
allocations. The processor supports IEEE CRC32. ARM processes eight
little-endian bytes per instruction followed by single bytes for the tail.
The x86 SSE4.2 CRC32 instruction uses CRC32C, so x86 uses the portable path.

| Compiler | Bytes | Before | Portable | Dispatch | Go |
|---|---:|---:|---:|---:|---:|
| 904488c | 64 | 18.17 | 21.24 | 958.73 | 8172.42 |
| 904488c | 4096 | 11.58 | 12.68 | 1714.08 | 8024.24 |
| 904488c | 1048576 | 11.89 | 12.91 | 1792.53 | 7941.12 |
| 93d9b7c | 64 | 225.22 | 196.89 | 14959.14 | 8349.62 |
| 93d9b7c | 4096 | 214.69 | 200.73 | 8433.68 | 8323.38 |
| 93d9b7c | 1048576 | 215.73 | 200.86 | 8043.64 | 8059.01 |

The [PR compiler](m1-904488c.csv) builds the stdlib without optimization.
For the [optimized run](m1-93d9b7c.csv) build the compiler from
`93d9b7c` (PR #49) and supply its executable via `--compiler`, keeping
both stdlib inputs unchanged. This shows why compiler flags matter even
for hardware intrinsics. With #49 alone the portable table was slower
than the prior 16-entry variant. These host measurements do not predict
x86 performance.

The [older Linux measurements](results-2026-12-27.csv) used the original
bitwise baseline and two table candidates. Their harness and environment
are recorded in the benchmark directory at commit `904488c`.
