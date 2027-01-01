# Base64: Go Strict semantics and reservation evidence (2026-12-27)

This is optional, external comparison tooling. No Go, Python or Rust
benchmark source is used to build the standard library or run its normal
tests. The codec implementation and its public signatures are unchanged.

## Semantics

The reference is Go `encoding/base64.StdEncoding.Strict()` with the
standard alphabet and padding. We exercised 25 named cases through the
actual Legacy and Go libraries. The 5 canonical cases (including empty
and both tail lengths) returned identical bytes. Both rejected 14 malformed
cases: nonzero unused bits, wrong or interior padding, missing padding,
spaces/tabs, URL alphabet and non-ASCII text. The 6 intentional differences
were exactly CR/LF cases. Go Strict still ignores CR and LF even in the
middle of a group or padding; Legacy checks the original UTF-8 bytes and
requires a canonical contiguous block of text.

Examples (escape notation denotes literal CR/LF bytes):

| Input | Legacy | Go Strict |
|---|---|---|
| `Zg==` | `Ok([102])` | hex 66 |
| `Zh==` | `NonZeroRestBits(1)` | error |
| `Zm9=` | `NonZeroRestBits(2)` | error |
| `Zm9vZh==` | `NonZeroRestBits(5)` | error, partial hex 666f6f |
| `Zg==Zm8=` | `InvalidPadding(2)` | error, partial hex 66 |
| `Zm8=AAAA` | `InvalidPadding(3)` | error, partial hex 666f |
| `Zg===` | `InvalidLength` | error, partial hex 66 |
| `Zg==\r\n` | `InvalidLength` | hex 66 |
| `Z\r\ng==\r\n` | `InvalidCharacter(1)` | hex 66 |
| `Zm9v\r\n\r\n` | `InvalidCharacter(4)` | hex 666f6f |
| `\r\n\r\n` | `InvalidCharacter(0)` | empty |
| `Zg=\r\n=` | `InvalidLength` | hex 66 |

Legacy's length check precedes its alphabet/padding check, and there is
**no partial decoded list on error**, including when earlier blocks were
valid. Go can return bytes and an error together. These different public
contracts are deliberate, not compatibility defects. Go's error offsets
and Legacy's typed error variants are not asserted to be equivalent.
Legacy's `Str` is UTF-8, and offsets refer to original bytes, not runes.
The native Rust integration test retains its existing independent
24-bit-word reference and all possible final sextet tests; the additional
explicit CR/LF, intermediate padding and preceding-valid-block cases run
in both Dev and Prod with no external test dependency.

See [inputs](cases.csv) (hex avoids ambiguous line endings) and
[raw reference outcomes](reference-cases-2026-12-27.csv) for every case.

## Reproduce the benchmark

On Linux with the normal Legacy Rust toolchain, Go, Python 3, GNU `size`
and optionally `taskset`, from the checkout root:

```sh
(cd legacy && cargo build --locked --offline)
python3 legacy/benchmarks/encoding/run.py \
    --compiler legacy/target/debug/legacy --stdlib stdlib \
    --cpu 8 --samples 7 --target-ms 250 \
    --output /tmp/legacy-base64-review-results
```

Choose an available CPU or omit `--cpu`. The script makes fresh caches
and builds real Legacy Dev/Prod executables for the current codec and a
temporary 64-entry alphabet `match` alternative (not installed in the
library). Whole/invalid known-vector outputs must match. It then links the
exact stdlib rlib used by the Prod build into an **external** Rust
harness with `rustc --edition=2024 -C opt-level=3 -C overflow-checks=yes`.
The original measured run compiled the Legacy Prod probe; the
reproduction script also checks Dev. It does not hand-translate or
recompile the algorithm with a different optimization level.
Go uses `go build -trimpath`, GOMAXPROCS=1 and GOGC=100.
The input is deterministic non-secret bytes
`((i * 73 + 19) ^ (i >> 8)) & 255`. Go independently generates the
reference string before any timed calls; both programs load both buffers
outside the timer, do a warm-up and compare **every output byte** against
the reference. Timed Legacy calls consume outputs with `black_box`. Go
uses `EncodeToString` and `Strict().DecodeString`, the analogous
allocating public operations, and consumes each result length. Inputs,
warm-up, equality assertions, setup/calibration and reporting do not
count toward throughput. Outputs are freed or become collectible after
each iteration. Neither the Go preallocated-destination API nor Legacy
streaming is being benchmarked.

The Legacy counting allocator records calls and requested bytes for
allocation/reallocation, plus the address/size of its most recent
allocation during a single-call witness. The harness asserts that for
every nonempty input *exactly one allocation*, no reallocations, and
the returned String/Vec's pointer and capacity equal that allocation.
Only a Boolean is recorded; addresses are never logged. With the
ordinary allocator and measured inputs this excludes a second heap
buffer/copy at the return boundary; `String::from_utf8` also validates
the Vec and moves it in the emitted Rust. Decode receives `&String` and
the encoded byte access borrows it; no full input String copy is emitted.
Nothing here promises that every platform's allocator grants exactly
the requested capacity. Go reports runtime MemStats deltas (includes
allocator size-class rounding and possibly small runtime allocations),
not exact Rust allocator request sizes or pointer identity.
Linux `VmHWM` is collected after counters for the whole process,
including both input buffers, runtime, warm-up and reporting code; it
is not standalone algorithm memory. A zero value means unavailable.

## Allocation results

Actual Prod-loaded Legacy rlib at branch head
`0ffc007b62887bb996229a36000d08bfad5d4414` (same codec as this follow-up).
Both original and temporary trial passed 28 single-call witnesses
(7 lengths × 2 directions × 2 variants). Empty input used no allocation;
each nonempty output had one allocation, 0 reallocations, and retained
the same allocated pointer. In the 1 MiB example:

| Direction | Requested allocation (bytes) | Output length | Capacity | Reallocations | Same pointer |
|---|---:|---:|---:|---:|---|
| encode | 1,398,104 | 1,398,104 | 1,398,104 | 0 | yes |
| decode | 1,048,578 | 1,048,576 | 1,048,578 | 0 | yes |

At raw lengths 1,048,577 and 1,048,578, decode retained the same
1,048,578-byte reservation with 1 or 0 unused bytes respectively.
For raw lengths 1, 2, 3, encode allocated 4 bytes and decode retained
3 bytes, with output lengths 1, 2, 3. Empty zero-capacity results have no
allocation address to match. The capacity formulas are unchanged:
`4 * ceil(n / 3)` for encode and `3 * (m / 4)` for a valid *encoded*
length `m` (the decoder reserves up to two extra for the final padding).
The normal Rust integration tests run in both Dev and Prod and the
measurement harness verifies the actual Prod rlib, not a surrogate.

See [all reservation witnesses](reservation-witness-2026-12-27.csv).

## Throughput results

7 samples per direction and variant, alternating variant order to
reduce time drift; sample lengths calibrated to approximately 250 ms,
at least one whole operation. CPU affinity #8 on AMD EPYC 9V74 80-Core
Processor (9 logical CPUs exposed), Debian 13.7 (trixie), Linux 6.18.64
x86_64, Rust 1.101.0 (4fe83d837 2026-12-22), Legacy 0.0.2, Go go1.27.4
linux/amd64. Variants ran serially within the harness, but VM scheduling,
host load and CPU frequency were not isolated. These numbers characterize
this toolchain and machine, not a language-wide ranking.

Raw input length is 1,048,576 bytes; encoded input length is 1,398,104
bytes. Throughput means **input** MiB/s (encoded bytes for decode,
raw bytes for encode), median [min–max].

| Direction | Existing Legacy | 64-entry match trial | Go |
|---|---:|---:|---:|
| encode | 7.38 [6.43–8.21] | 9.12 [8.52–10.05] | 867.68 [763.77–1213.85] |
| decode | 9.16 [5.91–11.68] | 10.01 [7.18–12.56] | 1067.08 [832.83–1432.03] |

Median latency per call: 135.547 / 109.707 / 1.152 ms encode;
145.586 / 133.186 / 1.250 ms decode (existing / trial / Go).
Allocation counts and bytes/op over all timed samples:

| Direction, variant | Allocations/op | Bytes/op | Reallocations/op (Legacy) | Peak RSS KiB |
|---|---:|---:|---:|---:|
| encode existing | 1 | 1,398,104 | 0 | 4872–4880 |
| encode trial | 1 | 1,398,104 | 0 | 4880–4884 |
| encode Go | 2 | 2,801,664 | not measured | 7944–7960 |
| decode existing | 1 | 1,048,578 | 0 | 4532–4536 |
| decode trial | 1 | 1,048,578 | 0 | 4532–4540 |
| decode Go | 1–1.0038 | 1,056,768–1,056,768.06 | not measured | 10440–10692 |

Go's one additional runtime allocation in one decode sample is included
in the MemStats range; its bytes are allocator-accounted, not the
same accounting method as Rust's request bytes. All Legacy samples
retained the reservation as above. See [42 raw samples](results-2026-12-27.csv).

## Recommendation

Keep the existing Legacy range-based alphabet mapping. The optional
pure-Legacy 64-entry match trial improved the encode median by ~24% in
this run, but requires 64 literal arms instead of the current short
range rules. Its ~9% decode increase lies within the observed variation,
and neither variant saves an allocation. The trial is fully reproduced
by the script but is not shipped in the stdlib. The original code
already keeps both input borrows and output reservation intact, with
typed errors and no partial result. Do not trade straightforward
validation for a large lookup source without stronger need and a stable
measurement.

The current compiler builds cached stdlib rlibs using
`-C debuginfo=0` with no opt-level in `legacy/src/stdlib-loader.rs`,
even when the application is built with `-p prod`
(`legacy/src/driver.rs` optimizes the application at level 3).
This is a material confounder in the large residual gap to Go.
A separate compiler change could evaluate profile-aware stdlib
optimization and cache identity, then rerun the same input comparison.
No compiler change, native algorithm replacement, cryptographic
claim, dependency or API expansion is included here.
