# JSON Alpha — functional checks and quiet comparison

This protocol supersedes the older parser and scanner timing recipes for
current comparisons. The matrix was checked **functionally only** on
30 December 2026 with Rust 1.100.1, Go 1.27.5, Python 3.15.3 and macOS
arm64. The 75 cases matched Python for both products in Dev and Prod
and for Go. Both the instrumented and uninstrumented Legacy binaries ran
the witness path. No timing or allocation samples were collected.

## Functional run

From the repository root with installed Rust, Go and Python 3.11+ tools,
no downloads or nonstandard libraries. The driver creates a private
package cache for each build. It never runs measurement loops by default.

```sh
set -eu
unset LEGACY_STDLIB
work=$(mktemp -d)
export CARGO_TARGET_DIR="$work/target" CARGO_BUILD_BUILD_DIR="$work/build"
export LEGACY_CACHE="$work/cache" GOCACHE="$work/go"
(cd legacy && cargo build --locked --offline)
python3 verification/json/matrix.py --legacy "$CARGO_TARGET_DIR/debug/legacy"
```

Add `--baseline /absolute/path/to/old/legacy` to check the second product
as well. The functional run can use an archive build. For the pre-change
witness this was a local Git archive of
`2f6f8c2920718a7e22fb23999592a51a7a1f1c94`.

## Measurement on a quiet host, separately

Reserve a quiet Linux host with no Docker CI, other builds or benchmarks.
Choose an allowed isolated physical core, keep its SMT sibling idle and
record power policy, host or VM type, CPU model and competing load before
and after. From the clean candidate checkout run the following in Bash.
Keep the same compiler, linker and Go versions for both products. Use
fresh build directories. The local clone below reads the committed
baseline without changing an existing checkout.

```bash
set -euo pipefail
unset LEGACY_STDLIB RUSTFLAGS CARGO_ENCODED_RUSTFLAGS GOFLAGS GOEXPERIMENT
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 GOMAXPROCS=1
export GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
root=$PWD
work=$(mktemp -d)
export GOCACHE="$work/go" TMPDIR="$work"
base=2f6f8c2920718a7e22fb23999592a51a7a1f1c94
test -z "$(git status --porcelain)"
git merge-base --is-ancestor "$base" HEAD
git clone --local --no-checkout "$root" "$work/pr13"
git -C "$work/pr13" switch --detach "$base"
test "$(git -C "$work/pr13" rev-parse HEAD)" = "$base"
for label in candidate baseline; do
  checkout=$root
  if [ "$label" = baseline ]; then checkout="$work/pr13"; fi
  export CARGO_TARGET_DIR="$work/$label-target"
  export CARGO_BUILD_BUILD_DIR="$work/$label-build"
  export LEGACY_CACHE="$work/$label-cache"
  (cd "$checkout/legacy" && cargo build --locked --offline)
  "$CARGO_TARGET_DIR/debug/legacy" --version
done
taskset -pc $$
cpu=${CPU:?set CPU to the reserved logical CPU number}
{
  date -u
  uname -a
  lscpu
  git rev-parse HEAD HEAD^{tree}
  git rev-parse "$base" "$base^{tree}"
  rustc -vV
  (cd legacy && cargo --version)
  go version
  python3 --version
  uptime
  taskset -c "$cpu" taskset -pc 0
  cat "/sys/devices/system/cpu/cpu$cpu/cpufreq/scaling_governor" || true
} > "$work/host.txt"
taskset -c "$cpu" python3 verification/json/matrix.py \
  --legacy "$work/candidate-target/debug/legacy" \
  --baseline "$work/baseline-target/debug/legacy" \
  --measure "$work/results.json"
uptime >> "$work/host.txt"
printf '%s\n' "$work/host.txt" "$work/results.json"
```

Save both files together. Discard a run affected by competing work or
an unstable frequency regime, document why and repeat the complete run.
The measurement path checks the Git revision in each debug CLI version.
The package loader builds Dev with opt-level=0 and Prod with opt-level=3,
both with overflow checks. The matching Rust driver links the real JSON
rlib and searches the runtime and **all** generated package directories
(including text, map, data:list and their generated dependencies).
Each product/profile/mode uses its own executable. No CLI startup, fixture
generation or compilation is in the timed region.

## Inputs and result checks

[Python](../legacy/verification/matrix.py) constructs exact inputs and preserves decimal strings
through JSON number callbacks. It independently computes sorted compact
trees, source-order compact text and the expected lexical stream for this
fixed corpus. Before sampling, it checks every output byte from
[Legacy](benchmark_documents.rs) and [Go](benchmark_documents.go),
including tokens for the reader, and runs each operation once without
rendering the witness. The sample loop checks aggregate success counts,
token counts or byte lengths. The full byte comparison is outside it.

- Ten documents include 1, 32 and 8192 nines, an empty array, unsorted
  nested UTF-8 data with an exponent, 1/32/512 unsorted three-key records
  containing 9007199254740993, an escape-heavy string and depth 64.
  For each, compare parse, compact sorted write on a prebuilt tree,
  parse plus write, standalone fragment writing and three reader widths.
  Also check the three number scans and empty/adjacent fragment sequences.
- Limits use source byte length for byte, count and member bounds and
  depth 128. Inputs were chosen so that sorted compact output fits that
  bound. Legacy preserves number lexemes. Go decodes to interface values
  with UseNumber and checks EOF. Go has its own duplicate, Unicode and
  allocation policies. All measured documents are valid and unique-key.
- The incremental reader gets slices of 1, 64 or 4096 bytes. Go receives
  an io.Reader capped to that width, subject to its own buffer size.
  Its structural Token API omits commas and colons. Python removes these
  only for the Go token witness. Compare time per document or source byte,
  not time per token across different token counts.
- Fragment input is prepared before sampling. The Go adapter recovers
  punctuation from source spans, marshals scalars and adds scalar gaps.
  Legacy opens and finishes a bounded writer every iteration. Neither
  measured loop concatenates fragments or performs destination I/O.

## Reading the evidence

Each process warms up three times. Per case, rotate the five product/profile
and Go entries twice for ten timings each and separately take three
allocation samples per entry. Iterations use a 300,000-byte target
(4,000,000 for number scans) divided by input size, clamped to 10–100,000.
The JSON contains input and binary hashes, iteration counts, raw totals
and per-call min/median/max for nanoseconds, calls and bytes.

Only the Rust binary built with `--cfg count_allocations` links the existing
[allocator counter](../../../text_diff/.dev/references/text_diff/allocations.rs).
Its counts include resize requests at the full new size. Go reads
runtime.MemStats Mallocs and TotalAlloc deltas in separate processes from
timings. Go size classes, runtime work and GC differ from Rust allocator
requests. Neither metric measures peak resident memory. A nonempty
document write is a positive control for both counters.

The [old 8192-digit result](NUMBERS-REVIEW.md) was 33.065 µs against
22.811 µs with overlapping ranges under concurrent load. Legacy checks
an exact token with size and typed offset errors, repeatedly looking up
digits via checked indexes. Go json.Valid scans a complete document and
returns a Boolean. Both perform linear work here. The old Rust allocator
was linked throughout but reported zero allocations for this operation,
so allocation increments cannot by themselves explain that difference.
Inspect the size trend and ns/byte at both revisions, compare standalone
validation with parse and bytewise reading, and investigate a persistent
gap with separate profiling before attributing it to a particular check.
Report spread and regressions independently of the functional results.
There is no timing threshold or performance approval in this change.
