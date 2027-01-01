# Scan cursor: memory and sequential UTF-8 comparison (2026-12-27)

Optional external tooling only. The actual cursor implementation, API,
dependencies and compiler are unchanged. Go and the Rust measurement
harness are not requirements for Legacy or its normal tests.

## Reproduce

On Linux with the normal Rust toolchain, Go, Python 3 and optional
`taskset`, from the checkout root:

```sh
(cd legacy && cargo build --locked --offline)
python3 legacy/benchmarks/scan/run.py \
    --compiler legacy/target/debug/legacy --stdlib stdlib \
    --cpu 8 --samples 5 --target-ms 100 \
    --output /tmp/legacy-scan-results.csv
```

Choose an available CPU or omit affinity. The script constructs two
deterministic valid UTF-8 fixtures of exactly 1,048,576 bytes each:

- ASCII: repeat `abc\r\n\tz\n` (8 bytes, 8 scalars);
- Unicode: repeat `aé中😀e\u0301\r\n\t` (16 bytes, 9 scalars).
  The combining acute accent is a separate scalar, and CR/LF are
  separate too.

It builds real Legacy Dev and Prod probes using separate fresh caches
and checks their emitted results. The external Rust harness links the
**exact** stdlib rlib selected by each profile using `rustc --edition=2024
-C opt-level=3 -C overflow-checks=yes`, without recompiling the algorithm
or replacing stdlib optimization flags. Timing uses the Prod rlib.
Go uses `go build -trimpath`, GOMAXPROCS=1 and GOGC=100. Its comparator
is a small sequential position cursor over a borrowed valid UTF-8 string,
using `unicode/utf8.DecodeRuneInString`, advancing the byte offset and
counting LF and scalar columns exactly as Legacy. It does not collect
a rune list. Go validates input UTF-8 before measurement (Legacy starts
with an already-valid String). Go's initial construction is O(1), so
report its initialization as latency, not misleading input throughput.

We measure constructor alone, full read without an extra peek, and
full read checking a separate peek on every scalar. Traversal timing
excludes cursor initialization. Each repetition begins with a fresh
cursor. File reads, fixtures, initial reference computation,
warm-up/equality assertions and reporting are outside timing; both
traversals compute a rolling u64 checksum and count scalar values, and
the peek/read equality assertion is inside the measured peek/read
traversal for both. One independent Rust char-iterator reference and
one independent Go range reference check their results outside timing;
the script also checks identical hashes and final positions across
both languages and profiles. The EOF read also checks that the
Legacy typed error contains the correct position. No strings or huge
lists are printed during timing. Timed repetitions alternate language
order, calibrated to roughly 100 ms per sample.

Rust's counting global allocator counts allocation and reallocation
requests and requested bytes in the measured phase. These bytes count
reallocation requests cumulatively; they are not retained bytes.
Go uses runtime MemStats deltas (includes runtime overhead and allocator
size classes; no direct reallocation-specific counter). Linux VmHWM
is whole-process peak RSS, including original text, runtime, warm-up
and reporting; it is not just the list. For each Legacy sample a separate
full peek/read witness verifies no allocation, no reallocation, the
same backing Vec address, capacity and length before and after the
traversal. Only a Boolean is recorded; addresses are never logged.
The generated Rust takes `&Cursor` for peek, `&mut Cursor` for read and
borrows `&[u32]` in the internal lookup (from the Vec); it does not clone the list.

## Observations

Actual toolchain: Legacy 0.0.2 from
`b8f746881aaeaae4b24694e300cf2e04750488fd`, Rust 1.101.0
(4fe83d837 2026-12-22), Go go1.27.4 linux/amd64, Debian 13.7,
Linux kernel 6.18.64 x86_64, AMD EPYC 9V74 80-Core Processor as 9
exposed logical CPUs, affinity CPU 8. Five runs per combination.
The harness executed serially, but other VM workloads and scheduling
were not controlled. Results characterize the present toolchain, not
languages in general.

| Fixture | Scalar count | Final offset | Final line | Final column | Cross-language hash |
|---|---:|---:|---:|---:|---:|
| ASCII | 1,048,576 | 1,048,576 | 262,145 | 1 | 15761986676227973925 |
| Unicode | 589,824 | 1,048,576 | 65,537 | 2 | 7208777941760156453 |

Every measured Legacy constructor used 3 allocator requests (including
2 reallocations), totaling 7,340,060 requested bytes across the
growth operations. The **retained list capacity** in both cases was
1,048,580 U32 = 4,194,320 bytes. ASCII scalar payload is 4,194,304
bytes, Unicode scalar payload 2,359,296 bytes with more unused
capacity. Thus the original UTF-8 source can coexist with a roughly
4 MiB reserved list for a 1 MiB source; scalar count and capacity
growth matter. The capacity values are measured implementation details,
not API promises. Go's borrowed UTF-8 cursor stores the source string
and coordinates without a separate scalar list.

**Every measured Legacy read-only and peek/read traversal made zero
allocator requests, zero reallocations and allocated zero bytes.**
All pointer/capacity/length witnesses were unchanged, including the
separate Dev witness for both 1 MiB fixtures. Go's traversal and
constructor intervals likewise reported zero allocation in these
samples. Initial Legacy list allocation is real; accesses do not make
copies of that list. Process peak RSS ranges for init / read /
peekread, KiB:

| Fixture | Legacy init / read / peekread | Go init / read / peekread |
|---|---|---|
| ASCII | 6220–6228 / 6208–6228 / 6228–6232 | 4408–4424 / 4404–4416 / 4404–4420 |
| Unicode | 4428–4468 / 4436–4448 / 4428–4448 | 4404–4428 / 4404–4412 / 4408–4432 |

Reserved memory is not identical to resident pages (especially spare
Unicode list capacity). RSS cannot be used to subtract an exact
per-algorithm memory component.

Median latency for complete phases, [min–max], with millisecond values
unless ns is explicitly indicated:

| Fixture, phase | Legacy Prod | Go sequential |
|---|---:|---:|
| ASCII init | 17.208 [15.986–18.128] ms | ~12 [11–15] ns |
| ASCII read | 62.942 [57.911–85.030] ms | 4.899 [4.606–5.507] ms |
| ASCII peek/read | 85.709 [82.950–166.765] ms | 7.083 [6.182–7.857] ms |
| Unicode init | 11.957 [10.656–12.643] ms | ~11 [10–21] ns |
| Unicode read | 38.589 [36.477–43.677] ms | 3.510 [3.168–4.092] ms |
| Unicode peek/read | 47.243 [44.381–49.903] ms | 5.226 [5.094–5.328] ms |

Traversal MiB/s (original UTF-8 input bytes; median [min–max]):

| Fixture, phase | Legacy | Go |
|---|---:|---:|
| ASCII read | 15.89 [11.76–17.27] | 204.13 [181.58–217.11] |
| ASCII peek/read | 11.67 [6.00–12.06] | 141.18 [127.28–161.76] |
| Unicode read | 25.91 [22.90–27.41] | 284.93 [244.36–315.62] |
| Unicode peek/read | 21.17 [20.04–22.53] | 191.34 [187.68–196.32] |

Legacy's eager constructor alone processed ASCII at 58.11
[55.16–62.55] MiB/s and Unicode at 83.63 [79.10–93.84] MiB/s.
It does a real decoding pass; Go's cursor construction merely stores
references/coordinates. The large traversal gap is also confounded
by current compiler policy: the stdlib loader compiles cached rlibs
without an opt-level even in application Prod, while the application's
Rust invocation uses opt-level=3. No synthetic change to those flags
is made here. See [60 raw samples](results-2026-12-27.csv).

## Consequences for regex and TOML

Keep the existing public `Cursor` and its checked scalar/position
semantics. No per-access list copy needs fixing. For large sequential
inputs future streaming or byte-indexed scanner design may avoid the
initial decoded list; that would be a separate API/design decision,
especially because the current list and index fields are public.
An exact-capacity pre-count would reduce spare capacity for some
Unicode inputs, but introduces a second decoding pass; do not make
that tradeoff without measuring it independently.

[regex](../../../stdlib/regex/TODO.md) and
[toml](../../../stdlib/toml/TODO.md) must not assume normalization:
CRLF is two readable values, CR advances one scalar column, LF
starts the subsequent line at column 1, and byte offsets advance
by original UTF-8 width. CR alone, tabs, combining marks, U+2028 and
other scalars do not become LF. Regex anchor/class rules and TOML
newline/escape grammar therefore need explicit decisions at the
consumer boundary. No visual-column/grapheme or newline normalization
is implicitly supplied by scan; no parser implementation is added.

## Incremental raw-byte scanner (28 December 2026)

`run-incremental.py` measures actual emitted scan rlibs with
`incremental.rs`, outside the compiler process. Example:
`python3 legacy/benchmarks/scan/run-incremental.py --compiler legacy/target/debug/legacy --stdlib stdlib --output /tmp/scan-incremental.csv --sizes 65536 --chunks 1 64 4096 --samples 3`.
Raw local results: `incremental-results-2026-12-28.csv` (72 records,
three repetitions per fixture/profile/chunk/mode, all counts/digests
and final positions verified against independent Rust char indices
and line spans; no timing comparison with prior full-source scanner).
Production medians on the local Linux cloud, 64 KiB repetitive source:

| Source / chunk bytes | Scalar ms / allocation calls | Lines ms / allocation calls |
|---|---:|---:|
| ASCII / 1 | 1.969 / 0 | 3.137 / 0 |
| ASCII / 64 | 1.728 / 0 | 2.032 / 0 |
| ASCII / 4096 | 2.733 / 0 | 2.820 / 0 |
| Unicode / 1 | 2.026 / 28,672 | 5.078 / 57,344 |
| Unicode / 64 | 1.079 / 0 | 1.399 / 0 |
| Unicode / 4096 | 0.856 / 0 | 1.134 / 0 |

Unicode one-byte chunks request 45,056 scalar / 90,112 line allocation
bytes (no reallocations), due to bounded carry and line-state copies.
The repetitive fixture happens to align with larger chunk sizes; do
not generalize zero allocations to arbitrary splits. Times are local
noisy medians, include digest work, not an end-to-end throughput
guarantee or claim about other CPUs. The independent Go/Python
`incremental_reference.py` checks 146 partitions and 5,410 exact rows
per profile, separate from the benchmark.

## Scan comparison, 29 December 2026

Reproduce from `legacy/` with the checkout's debug CLI, Python 3, Rust and
Go. The baseline uses the exact scan sources from
`6fa9b4f12f1a619b7d7dc3709d4ab268e9a045a0`. The main integration did
not change them. Use a fresh directory for each source snapshot.

```sh
baseline=$(mktemp -d)
GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0 git -C .. archive 6fa9b4f12f1a619b7d7dc3709d4ab268e9a045a0:stdlib | tar -xf - -C "$baseline"
python3 benchmarks/scan/compare.py --baseline "$baseline" --output target/scan-direct.csv
python3 benchmarks/scan/incremental_reference.py target/debug/legacy
```

Apple M1 Max, arm64, macOS 27.3.1, MACOSX_DEPLOYMENT_TARGET=14.0,
Rust 1.100.1, Go 1.27.5, GOMAXPROCS=1, Legacy 0.0.2.
Each library was compiled in a fresh cache by the same CLI for Dev and
Prod. Standalone Rust drivers at opt-level 3 link the actual rlibs.
Five passes alternate the order of Go, baseline and candidate builds.
Each input is loaded before timing. Both implementations count scalars or
spans, hash the results and track final byte, line and column. The runner
checks all five outputs across languages and builds for each case. The
reset measurement separately validates both endpoint positions 16 times.
Go uses a direct loop on valid fixtures with FullRune/DecodeRune for
chunks, bytes.Count and RuneCount for resets. It omits Legacy's public
state checks, per-call error objects and transactional line rollback.
Timing includes digest work and allocation counters. Allocator calls in
Rust also pay for atomic counters, so timing differences on split data
cannot be attributed solely to decoding.

The 1,425 timed records cover empty and 8-byte inputs, 32,768 short
tokens, repeated ASCII and mixed Unicode with CRLF, and single lines of
64 and 256 KiB. Chunk sizes of 1 and 63 split Unicode scalars, 4096
aligns on this fixture. Small cases check behavior only. Selected
medians in microseconds per input [min–max], 64 KiB unless specified.

| Workload | Previous Prod | Current Prod | Go |
| --- | ---: | ---: | ---: |
| ASCII Next | 577 [560–637] | 536 [520–724] | 211 [209–231] |
| ASCII Peek + Next | 647 [645–678] | 596 [585–676] | 302 [299–543] |
| Unicode Next | 302 [287–308] | 280 [272–336] | 167 [162–168] |
| Unicode Peek + Next | 352 [348–356] | 358 [348–362] | 263 [257–270] |
| Unicode checked reset pairs ×16 | 464 [446–498] | 491 [463–582] | 22 [22–157] |
| Short tokens | 1116 [1089–1333] | 856 [802–899] | 217 [216–230] |
| Unicode tokens | 401 [388–597] | 290 [289–297] | 181 [179–182] |
| ASCII lines | 879 [874–1004] | 333 [326–391] | 192 [192–201] |
| Unicode lines | 434 [404–435] | 209 [187–228] | 158 [157–161] |
| Single line, 64 KiB | 553 [539–688] | 233 [229–311] | 173 [172–175] |
| Single line, 256 KiB | 2251 [2225–2280] | 951 [932–966] | 708 [692–736] |
| Unicode scalar, 1 byte | 1938 [1933–2133] | 1325 [1300–1367] | 376 [374–615] |
| Unicode lines, 1 byte | 3421 [3371–3654] | 1973 [1848–2083] | 375 [357–379] |
| Unicode scalar, 63 bytes | 806 [805–857] | 584 [573–595] | 173 [172–179] |
| Unicode lines, 63 bytes | 912 [902–915] | 520 [503–521] | 172 [171–181] |
| Unicode scalar, 4096 bytes | 771 [741–817] | 552 [548–566] | 170 [169–172] |
| Unicode lines, 4096 bytes | 842 [814–923] | 484 [471–553] | 159 [157–189] |

Dev medians for Unicode with one-byte chunks fell from 9120 to 8503 µs
for scalars and 19911 to 14709 µs for lines. Full-source Unicode lines
fell from 5685 to 1839 µs in Dev. The single-line result at quadruple
length is consistent with linear work. Token and line loops now decode
the current scalar once. The repeated Unicode lookahead and reset medians
are slightly higher with overlapping ranges. Checked reset still counts
the entire prefix and the final line, and is particularly expensive
relative to Go on many short lines. For trusted local lookahead, copying
the three cursor coordinates avoids repeated prefix scans. These
measurements do not establish Go speed parity or a portable speed target.

The full-source operations, including the separately checked context
and span comparison, requested no heap memory. The Go reference
reported zero allocations with runtime.MemStats. Go keeps four local
bytes for split input. For Unicode chunks of one byte the old scalar
and line loops requested 28,672 / 57,344 allocations totaling 45,056 /
90,112 bytes. At 63 bytes the counts were 455 / 910 and totals 715 /
1,430 bytes. Both new loops requested **one 8-byte allocation** per
cursor at both split sizes, with zero reallocations. Aligned chunks and
ASCII needed none. A separate instrumented pass per chunk case tracks
peak additional live requested heap bytes relative to the start of the
loop. It repeats that value in the CSV for the five timings. The small
retained buffer raises that peak from 5 / 7 to 8 / 8 bytes at one byte
and from 3 / 6 to 8 / 8 at 63 bytes. These counts exclude stack space,
allocator rounding, the caller's source and process RSS. The scanner
retains at most three actual prefix bytes. The historical point-list
constructor and its footprint are unchanged.

## Checked resets and short chunks

Follow-up on 29 December 2026 against
`38bf7329f6b1d3586b9d400939bcdfd5d3033d2a` with the same M1 Max,
compiler versions, profiles and measurement windows described above.
Reproduce from `legacy/` with the local commit available.

```sh
baseline=$(mktemp -d)
GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0 git -C .. archive 38bf7329f6b1d3586b9d400939bcdfd5d3033d2a:stdlib | tar -xf - -C "$baseline"
python3 benchmarks/scan/compare.py --baseline "$baseline" --small-chunks --samples 5 --output target/scan-r2-check.csv
```

All inputs are 64 KiB. The runner checks digest, count and coordinates
across Go and both builds in Dev and Prod. It alternates order over five
passes, producing 1,200 timed records. The local runs used an advisory
file lock shared with other benchmarks. Other system load was uncontrolled.
These are local observations with visible outliers, particularly for
one- and three-byte ASCII chunks. Values are median microseconds [min–max].

| Operation | Baseline Prod | Revised Prod | Go |
| --- | ---: | ---: | ---: |
| 16 reset pairs, ASCII | 464 [451–924] | 17.3 [16.6–19.2] | 22.2 [21.5–22.5] |
| 16 reset pairs, Unicode | 452 [445–488] | 16.8 [16.4–17.1] | 21.9 [21.2–22.5] |
| 16 reset pairs, no LF | 556 [555–592] | 61.7 [61.2–68.0] | 725 [714–764] |
| 16 reset pairs, only LF | 465 [463–553] | 16.9 [16.8–29.0] | 22.3 [22.1–22.6] |
| ASCII lines, 1 byte | 1624 [1581–4343] | 1012 [963–2401] | 270 [267–280] |
| ASCII lines, 3 bytes | 1073 [1010–3110] | 612 [588–1138] | 258 [253–263] |
| ASCII lines, 7 bytes | 963 [934–1062] | 538 [532–567] | 224 [222–252] |
| Unicode lines, 1 byte | 1911 [1867–2401] | 1452 [1404–1479] | 375 [371–386] |
| Unicode lines, 3 bytes | 997 [970–1016] | 740 [731–764] | 287 [284–289] |
| Unicode lines, 7 bytes | 794 [753–842] | 531 [529–577] | 217 [213–225] |
| Unicode lines, 63 bytes | 519 [509–579] | 372 [366–399] | 172 [172–173] |
| Unicode lines, 4096 bytes | 487 [482–494] | 345 [342–353] | 160 [158–163] |

In Dev, Unicode reset pairs went from 8813 [8756–9015] to
6401 [6361–6528] µs. Unicode lines in one-byte chunks went from
14754 [14682–14786] to 8774 [8724–9106] µs. Reset remained allocation
free. The split Unicode cases retained a single eight-byte allocation
and eight peak live heap bytes in both profiles and builds. ASCII and
aligned chunks required no allocations. Go still reads lines faster.

Checked reset validates the byte boundary, counts LF in 32-byte blocks
plus a tail, and counts scalars since the last LF. With zero breaks the
whole prefix is the last line. Neither source identity nor current
cursor coordinates are trusted. Time stays O(offset) with O(1) space.
The block reduction permits vectorization with checked arithmetic.
The line reader keeps provisional coordinates and a pending CR while
borrowing any partial scalar. Direct ASCII is used only within budget
with no retained prefix. A completed chunk no longer needs a second
decoder call to report input exhaustion. Errors leave the cursor intact.

A second local comparison alternated only the two Prod builds nine
times with the same borrowed and incremental drivers. For one-byte
ASCII chunks, baseline and revised line times were 1609 [1574–1621]
and 994 [962–1037] µs. For one-byte Unicode chunks they were
1840 [1818–1872] and 1421 [1397–1450] µs. Unicode reset pairs were
462 [443–507] and 17.2 [16.5–17.7] µs. These repetitions help check
the direction of change despite the outliers in the five-pass run.
