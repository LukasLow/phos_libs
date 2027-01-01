# Local actual library address benchmark

```sh
cd legacy
cargo build --locked
bash benchmarks/net/run.sh "$PWD/target/debug/legacy" dev
bash benchmarks/net/run.sh "$PWD/target/debug/legacy" prod
```

Pass actual built compiler path if custom target. Each run builds
a fresh profile cache and links the actual net/core/runtime rlibs
to an optimized Rust harness. Six valid numeric inputs (IPv4
short/max, ::, expanded IPv6, mapped dotted, max IPv6): canonical
text checked against Rust before timing. Each sample has 300,000
parse or formatting calls; five samples sequentially per profile.
CSV columns: operation,reps,inputs,elapsed_ns,allocation_calls,
requested_allocation_bytes,digest. Strings constructed outside
parse measurement; formatter includes final output string.
All digests matched corresponding Rust reference; parser had zero
measured allocation calls and bytes in every sample in both
implementations. Legacy format: 600,000 allocations (2/call),
13,350,000 requested bytes (44.5/call); Rust format 700,000
(2.33/call), 12,800,000 (42.67/call), on this exact corpus.
Local measurement 27 Dec 2026 on Linux x86_64 cloud VM, AMD EPYC
9V74, Rust 1.101.0, nine reported CPUs. Median ns/call (min–max):

| Profile | Legacy parse | Rust parse | Legacy format | Rust format |
|---|---:|---:|---:|---:|
| Dev | 1276.07 (1241.15–1465.36) | 45.94 (35.18–57.43) | 776.73 (745.50–855.30) | 136.90 (96.22–176.57) |
| Prod | 177.30 (165.60–190.38) | 44.27 (37.00–52.06) | 142.65 (132.53–144.55) | 110.96 (101.79–116.64) |

Prod parser is slower than Rust std here; no general performance
claim or timing gate. Borrowed core byte cursor calls and
generic dispatch are potential future optimization points.

## R3 — paired prior/new samples, 28 Dec 2026

The owner reported Mac M1 Max 5×300k numeric parse median 119 ns
(117–127) vs Rust 26 ns (25–26), and format 103 vs 122 ns. Those
are owner measurements, not reproduced on a Mac here. This local
measurement uses Linux x86_64 cloud VM, AMD EPYC 9V74, nine CPUs
visible, Rust 1.101.0, Go 1.27.4. No CPU pinning/frequency control;
other workloads and scheduling can vary. No machine-independent
speedup or latency threshold is claimed.

**Actual objects:** baseline owner head `8fb2d4df69839c94befd637a6d698e3e689653af`
(net tree `615882e8c0780c967a970d569e9f98a69edcaa02`). Candidate implementation
and focused tests at `2f6c6efd17c38afa809316724b7f11e2668eb92a`
(net tree `b212a7f26fc92b32ddb255d44410062c3b3603be`); same core tree
`8be9677f8316903418abeb292ce5178ac0e75572`. Both archived prior and new
stdlib sources were built using the **same actual** local compiler
`legacy 0.0.2-WIP (git 2f6c6efd17c3)` with distinct disposable caches
in Dev and Prod. The benchmark runner/harness commit is
`81f32f949fca814a53e83403bcf5938a9902697d` (no subsequent net code
change). Rebuild/load the desired compiler as needed, then from repo root:

```sh
prior=$(mktemp -d)
git archive 8fb2d4d stdlib | tar -xf - -C "$prior"
for profile in dev prod; do
  bash legacy/benchmarks/net/run-paired.sh "$PWD/legacy/target/debug/legacy" "$profile" "$prior/stdlib" "$PWD/stdlib" > "paired-$profile.csv"
done
go build -o /tmp/net-detailed legacy/benchmarks/net/detailed.go
for sample in 1 2 3 4 5; do /tmp/net-detailed | sed "s/^/$sample,/"; done > go-detailed.csv
# Put the three CSV files in a directory then pass it to summary.py.
python3 legacy/benchmarks/net/summary.py
```

Five processes per variant/profile; alternate prior/new vs new/prior
order in each sample. Each operation has 300,000 calls, six inputs ×
50,000 or one case × 300,000. All strings/addresses are initialized
before timing, actual compiled net/core/runtime rlibs are linked to
the identical optimized Rust harness; Rust standard reference in
both processes controls local load (same Rust std even when Legacy
library is Dev). Full canonical reference equality before timed loops,
matching digests and allocation deltas, no fixture-network I/O.
Separate Go processes use one logical processor and identical common
corpora; Go timing was not interleaved with the Rust/Legacy runs, and
`runtime.MemStats` process allocation counts/allocated bytes are not
identical to Rust GlobalAlloc requested bytes (allocator rounding,
runtime and GC may affect Go counts). No exact direct Go-vs-Legacy
speed ratio claim. All raw rows and reproducible summary:
[r3-2026-12-28](r3-2026-12-28/SUMMARY.md).

Corpus (six addresses, input bytes 9/15/2/21/16/39): `192.0.2.1`,
`255.255.255.255`, `::`, expanded `2001:0db8:0:0:1:0:0:1`,
`::ffff:192.0.2.1`, and eight full `ffff` words. Endpoint sizes
11/21/6/27/21/47 bytes, same address order, different ports 0/65535/
0/443/80/65535; no zone in numeric endpoint timing. Split/join uses
`example.test:443`, uppercase/root-dot and five-digit port,
`localhost:0`, `:65535`, bracketed uppercase IPv6, named scoped
IPv6 (sizes 16/19/11/6/16/16 bytes). Lexical Go comparison adds
numeric `ParseUint`/`FormatUint` with U16 bound; Go's underlying
SplitHostPort accepts a wider grammar, not performance-equivalent
validation on all strings. Rust has no matching general lexical
split/join API, no fabricated Rust reference. Invalid address corpus
includes leading zero, byte overflow, doubled `::`, five-digit hex,
invalid dotted tail, and raw zone (numeric-only Legacy/Rust reject;
Go accepts zones, so Go invalid-common is only the first five).
Invalid endpoints: `1.2.3.4:65536`, `[::1]:-1`, `::1:80`,
`[1::2::3]:80`, `example.test:80`, `[::1]80`. Error types and scope
boundaries validated separately by exact Dev/Prod tests, not inferred
from benchmark timing. Named zone and ASCII-slice behavior are tested,
not separate timed corpora.

Median ns/call (min–max), representative result subset:

| Operation | Legacy Dev prior → new | Legacy Prod prior → new | Rust Prod new | Go separate |
| --- | ---: | ---: | ---: | ---: |
| Numeric parse | 1410.9 (1306.2–1484.1) → 1094.3 (1010.3–1184.4) | 170.3 (166.9–196.2) → 133.5 (125.2–145.9) | 40.7 (36.1–44.5) | 54.7 (39.6–103.0) |
| Numeric format | 801.0 (662.1–860.2) → 743.5 (692.6–911.1) | 147.5 (135.1–155.4) → 151.8 (144.6–264.1) | 120.6 (98.5–199.7) | 84.2 (53.2–109.8) |
| Endpoint parse | 5891.2 (5116.3–6821.5) → 2481.3 (2421.9–2559.7) | 517.3 (466.4–640.0) → 280.1 (248.0–327.8) | 50.9 (47.5–69.6) | 65.7 (52.7–96.2) |
| Endpoint format | 3990.9 (3827.5–4138.3) → 1613.2 (1549.5–2005.0) | 485.1 (450.8–499.3) → 257.9 (256.9–339.8) | 140.1 (131.5–148.1) | 66.3 (59.8–112.4) |
| Split host/port | 1814.4 (1714.9–1834.8) → 1292.0 (1241.0–1479.9) | 131.0 (125.4–139.7) → 111.9 (108.6–124.7) | — | 20.0 (19.4–39.3) |
| Join host/port | 1964.6 (1750.2–2065.5) → 1483.0 (1163.6–1669.3) | 190.2 (180.1–201.1) → 163.2 (158.2–197.8) | — | 28.6 (26.9–50.1) |

Allocation calls/requested bytes per call in both Legacy profiles:
parse 0/0 → 0/0; format 2/44.5 unchanged; endpoint parse 2.67/47 →
2/34; endpoint format 9/107.33 → 8.33/95; split 1.33/13.17 and join
6/38 unchanged. Invalid endpoint 1.17/8.5 unchanged; invalid numeric
0/0. Rust numeric/endpoint parse 0/0. Go numeric/endpoint parse 0/0;
Go numeric/endpoint formatting 1 allocation (20/24 allocated bytes).
See all operations, case sizes, error samples and spread in raw summary.

**Hotspot evidence:** original detailed baseline ran first and showed
long IPv6 and generic-family dispatch cost. A parser-only interim run
(before endpoint changes) had lower medians but Rust reference also
sped up due to host scheduling, so not treated as causal. Final paired
sample median new/prior ratios: numeric parse Dev 0.77 / Prod 0.75;
Rust control 1.02/0.99; long IPv6 generic Prod 461.3 → 352.3 ns,
direct 462.9 → 354.4, short direct IPv4 unchanged (51.6 → 52.1).
Endpoint parse/format paired Prod 0.57/0.57, allocation counts improve.
Numeric format has overlapping spread and no improvement claim. New
parser is still materially slower than Rust/Go in this environment;
next measured work could target long IPv6 word accumulation/field
placement rather than changing language semantics or using native IP
parsers. No performance guarantee for a user's Mac or other machine.

## R4 — focused `::` fast path, 28 Dec 2026

The owner revision correctly noted the previous short direct `::`
regression (12.41 → 18.44 ns/call on the preceding paired run),
not a universal gain. The existing parser initialized all eight
words to zero and, after recognizing `::`, redundantly wrote all
zero words again. The new early return is reached only after
validation and only when a compression gap exists and no words
were parsed (the only legal input in that state is `::`). It does
not change the grammar, use a native parser or add a new special
address acceptance case. `""`, `":"`, `":::"` remain rejected.

Focused [raw samples and spread](r4-short-2026-12-28/SUMMARY.md):
prior exact `8cce9594df2f5eb403c092b3320ae8a37e342fe4` vs same
source with **only** the early return in `parse_ipv6.hl` (later
included in `a6645aac177f652e59da24267408325fdfe22d18`), same
existing local compiler and Rust toolchain as R3. Linux x86_64
cloud AMD EPYC9V74, nine visible CPUs, five alternating prior/new
process samples per profile, 300,000 calls each on five cases:
`::`, `::1`, `1::`, `::ffff:192.0.2.1`, eight full `ffff` words;
generic/direct Legacy and Rust std reference. Canonical outputs
and all timed digests/zero allocator measurements match. The
benchmark source's unused Rust import was removed after the run;
no timing logic changed. Later non-parser pure helper additions
were not present during the isolated measurement; no extrapolation.

```sh
prior=$(mktemp -d)
git archive 8cce959 stdlib | tar -xf - -C "$prior"
LEGACY_BENCH_SOURCE="$PWD/legacy/benchmarks/net/short.rs" \
  bash legacy/benchmarks/net/run-paired.sh "$PWD/legacy/target/debug/legacy" prod "$prior/stdlib" "$PWD/stdlib"
```

Observed local median per-call `::` Dev direct 161.56 → 58.32 ns
(paired ratio 0.36), generic 223.51 → 118.38 (0.53); Prod direct
22.53 → 20.28 (0.91), generic 28.04 → 16.63 (0.62); Rust control
Prod 37.51 → 36.14. Long exact IPv6 direct Prod 375.05 → 387.53
(median paired ratio 0.99), other cases mixed; no broad speedup
or exact restoration to the previous machine-run 12.41 ns claim.
This supports removing redundant work for the zero-address path;
noise/other workload, profile and benchmark order still matter.

## R5 · Borrowed endpoints and caller buffers, 29 December 2026

The [samples and summary](r5-2026-12-29/SUMMARY.md) compare implementation
`af04520ade48be64538354aea292c49a576cec83` with
`b5e00538d1075ccbda5d78f166e2b56b638ea65b`. The latter incorporates
main `e7bf0d5` and has the identical `stdlib/net` tree as the prior
PR head `4a09061558534061651d199c21d7b50846343bb2`. This keeps the
compiler and the other standard libraries constant. Both builds use
the same Legacy 0.0.2 compiler, Rust 1.100.1, Darwin 27.3.0 arm64,
Apple M1 Max. Go 1.27.5 uses its normal optimized build and one P.
The host was shared and CPU affinity and clock speed were uncontrolled.

Run from `legacy/` with `compiler` set to the absolute path of the locally
built Legacy executable. The runner builds separate cold caches, then
times only repeated operations on the compiled libraries. On this Mac
we set `MACOSX_DEPLOYMENT_TARGET=14.0`.

```sh
set -euo pipefail
out=$(mktemp -d)
mkdir "$out/prior"
git -C .. archive b5e00538d1075ccbda5d78f166e2b56b638ea65b stdlib | tar -xf - -C "$out/prior"
GOPROXY=off GOTOOLCHAIN=local go build -o "$out/go-net" benchmarks/net/detailed.go
export LEGACY_BENCH_APPEND=1
LEGACY_BENCH_GO="$out/go-net" LEGACY_BENCH_GO_CSV="$out/go-detailed.csv" \
  bash benchmarks/net/run-paired.sh "$compiler" prod "$out/prior/stdlib" "$PWD/../stdlib" > "$out/paired-prod.csv"
bash benchmarks/net/run-paired.sh "$compiler" dev "$out/prior/stdlib" "$PWD/../stdlib" > "$out/paired-dev.csv"
python3 benchmarks/net/summary.py "$out"
```

Five pairs alternate the order of baseline and candidate. Go runs
between them in each Prod pair. Each operation has 300,000 calls per
sample. The [Rust driver](detailed.rs) and [Go driver](detailed.go)
use six common inputs per mixed case, or two scoped endpoints. The
latter include a 64-byte zone and the longest all-hex IPv6 spelling.
The rejection sets cover empty input, bad octets, repeated compression,
bracket and port errors. The join rejection set is Legacy-only because
Go's join has no failure result. Go split includes checked U16 conversion,
but borrows its host and skips label and IP validation. Legacy returns
an owned host and validates both. Repeated Go zone lookups can reuse
interned zone data. Legacy owns the returned label.

The append test reuses capacity for 39 bytes. The baseline must produce
an owned string first. Setting `LEGACY_BENCH_APPEND=1` selects the new
direct append only for the candidate. The same driver can still run
against two older libraries without that option. Canonical and joined
strings are checked outside timing. The summary validates operation
counts, five sample IDs and matching digests across builds, profiles
and comparable reference operations. Rust and Legacy count allocator
calls including reallocations and requested bytes with the same atomic
counters enabled during timing. Go reports process-wide malloc and
allocated-byte deltas. These are allocation volumes, distinct from
peak live memory. Compilation, process startup and input generation
are excluded. No timing threshold is enforced.

### Interpretation

The IPv4 loop consumes four borrowed fields and checks the next decimal
digit against the remaining U8 range before multiplying. The IPv6 loop
scans a borrowed tail and clears only words left behind inside the gap.
Hex output uses shifts for each significant nibble. A Dev regression
for `::` was observed during development after adding two bounds-checked
lookups (27.3 to 37.5 ns in the direct call). The parser now checks both
characters in the only possible two-byte form before counting groups.
The mixed endpoint parser records offsets and borrows the host and port.
A successful unzoned endpoint went from two allocations and 34 bytes
per call to zero. A zoned endpoint now copies only the zone. Formatting
writes directly to the final byte vector before a checked UTF-8 transfer.

| Prod median ns/call | Prior | Candidate | Go | Rust |
|---|---:|---:|---:|---:|
| Numeric parse | 95.8 | 88.9 | 35.7 | 24.8 |
| Numeric format | 99.2 | 61.2 | 45.0 | 116.4 |
| Append to reused buffer | 102.7 | 38.3 | 33.2 | — |
| Endpoint parse | 181.3 | 138.0 | 49.5 | 30.7 |
| Endpoint format | 227.2 | 77.0 | 55.4 | 145.7 |
| Split | 90.7 | 76.0 | 17.8 | — |
| Join | 162.8 | 69.8 | 27.9 | — |

The mixed parser still trails Go and Rust. Prior and candidate ranges
overlap for some cases. For instance, numeric parsing spans 93.8–102.6
and 88.0–126.2 ns respectively. Timing outliers remain in the data.
Go split and join have weaker validation and different ownership.
Their results quantify that API cost gap without isolating the cost
of any one operation. See the summary for every case, including errors,
the two zone lengths, individual IP spellings, and the Dev profile.

## R6 · Numeric parsing, 29 December 2026

[Samples and ranges](r6-2026-12-29/SUMMARY.md) compare
`fd3971fef97f036b43086bfe075a084e4e5d4fec` with
`75401238c46e27fe67d04f6bf3d8cda5d211f816`. Use the R5 commands
with the former as the archive revision and `LEGACY_BENCH_APPEND=both`.
Both drivers now use the same buffer API. The compiler, host, Go build,
inputs, 300,000 calls per sample and five alternating pairs follow R5.
Go ran between the two Legacy processes in Prod. A local advisory lock
serialized participating benchmark processes. Other work ran concurrently,
so treat these as observations on this host. The medians below are in
ns per call. Go uses its normal optimized build.

| Workload | Dev prior | Dev new | Prod prior | Prod new | Go |
|---|---:|---:|---:|---:|---:|
| IP | 618.4 | 439.3 | 89.2 | 58.5 | 36.2 |
| Endpoint | 1032.3 | 705.1 | 137.2 | 75.7 | 49.2 |
| Zoned endpoint | 1793.0 | 1329.8 | 259.7 | 161.2 | 90.9 |
| Invalid IP | 195.3 | 129.0 | 25.7 | 16.7 | 35.5 |
| Invalid endpoint | 263.5 | 223.8 | 34.1 | 24.1 | 95.3 |

Each row improved in all five pairs in each profile. All unzoned cases
above recorded zero allocations in both Legacy builds. A zoned result
still owns one label, averaging 33.5 allocated bytes for the two inputs.
Go can reuse interned labels. Go and Legacy also construct different
error values on rejection.

The generated arm64 code called checked arithmetic helpers for digit
conversion, multiplication and index updates. IPv4 now walks the borrowed
input once and starts each octet from its first validated digit. IPv6
folds ASCII case, shifts subsequent nibbles into the word and advances
the byte offset once per group. A trial with an explicitly guarded
index per byte improved Prod but slowed Dev, especially for zones.
The retained version iterates over a borrowed tail. A shared byte search
finds the first closing bracket, colon or zone separator as appropriate.
A valid dotted quad proves the host grammar. A failed parse still checks
the host and port before returning the numeric address error.

The remaining Prod gap is largest on the full eight-word hex sample
(119.3 ns versus Go's 69.5) and the mapped address (74.1 versus 39.0).
The two-byte spelling and short dotted quad were already competitive in
this run. The parser still uses checked arithmetic and expands compressed
words in place. These timings do not isolate the cost of each step.
