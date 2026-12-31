# CSV review: external comparison and allocation probe

> Historical single-record measurements. The [stream and table review](STREAM.md) covers the extended API and current benchmark.

This directory contains optional standalone Go/Rust reference tools.
Neither is required to build Legacy or run its tests. The Legacy API is
unchanged: one strict record, owned field strings, zero-based Unicode scalar
error offsets. The parser advances a UTF-8 byte cursor by the scalar width,
uses one-byte lookahead only after ASCII quote/CR, and maintains a separate
scalar index. Its native bridges read one scalar, check a byte, push one
scalar into a String, or move the finished String into the output. The CSV
state machine, delimiters, escaping and all error decisions stay in Legacy.
The byte cursor starts at 0 and advances only by a decoded scalar's UTF-8
width or an extra ASCII quote/LF. Therefore it remains at a valid boundary
of the borrowed Str; the native scalar access cannot encounter invalid UTF-8
or end-of-input while the loop condition holds. No compiler or dependency
change, no full input or intermediate field scalar list, no streaming API.

A direct Legacy for-loop over a Str was also tried in Dev and Prod with
a two-scalar string: the compiler lowers iteration to .iter(), which Rust
String does not provide. len(Str) counts scalars, and the existing
text:code_points and text:view functions allocate owned lists (the former
List[U32], the latter bytes), rather than a borrowed Unicode iterator.
The narrow native scalar/byte access and push therefore still serve a
purpose without changing compiler semantics.

## Go reference

Run from the checkout root with Go and Legacy's existing Rust toolchain:

    unset LEGACY_STDLIB
    export GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
    go run ./verification/csv/compare.go
    work=$(mktemp -d)
    go run ./verification/csv/compare.go -legacy > "$work/compare.hl"
    printf 'name = "csv_compare"\n' > "$work/legacy.toml"
    (cd legacy && cargo build --locked --offline)
    cli="$PWD/legacy/target/debug/legacy"
    (cd "$work" && LEGACY_CACHE="$work/cache" "$cli" run compare.hl -p dev)
    (cd "$work" && LEGACY_CACHE="$work/cache" "$cli" run compare.hl -p prod)

Both tools receive the same input corpus. Go uses encoding/csv.Reader with
FieldsPerRecord = -1, LazyQuotes = false, TrimLeadingSpace = false; ReadAll
reads all records. Go's empty-input result is zero rows, not one row with an
empty field. Observed (values shown decoded, not display escaping):

| Input case | Go records | Legacy result |
|---|---|---|
| ordinary, empty fields, trailing empty, quoted empty | one record, same fields | same |
| doubled quotes | one record, quote unescaped | same |
| Unicode including combining mark | one record, same scalar sequence | same |
| embedded LF, embedded bare CR inside quotes | preserved | preserved |
| embedded CRLF inside quotes | CRLF becomes LF | preserves CRLF |
| empty input, lone LF, lone CRLF | zero records | one empty field |
| space-only | one field containing one space | same |
| final bare CR | stripped (one field "x") | BareCarriageReturn(1) |
| internal unquoted bare CR | part of the unquoted field | BareCarriageReturn(1) |
| second record | two records | TrailingData(2) |
| leading/trailing empty line | skipped | TrailingData(1) / TrailingData(3) |
| space after closing quote | Go parse error | AfterQuote(3) |

These differences are intentional, not interoperability promises. Go reports
line/byte-column diagnostics rather than Legacy's scalar offsets, and Go
quotes/describes strings differently in diagnostic output. The built-in
Legacy integration tests independently cover strict errors, UTF-8 width
boundaries and multibyte offsets.

## Allocation and throughput probe

Exact original implementation: commit 69bbb4c6e7ed75f78b93fe09fcbeef80a7786784.
The harness links the actual stdlib CSV rlib produced by a Legacy Prod build,
not a hand-written Rust translation. It separately measures exactly the old
native expression for the input copy, in isolation. The current Legacy
stdlib builder invokes rustc with debuginfo=0 and without an opt-level flag
even for this Prod-generated package; both harnesses are therefore compiled
with opt-level=0, not claimed as optimized release comparisons.

In a checkout containing this review, run (the scratch directory and pinned
CPU can be changed; keep inputs, builds and flags equal):

    root="$PWD"
    work=$(mktemp -d)
    git worktree add --detach "$work/baseline" 69bbb4c6e7ed75f78b93fe09fcbeef80a7786784
    unset LEGACY_STDLIB
    export CARGO_INCREMENTAL=0
    for variant in baseline current; do
      if [ "$variant" = baseline ]; then
        checkout="$work/baseline"
      else
        checkout="$root"
      fi
      (cd "$checkout/legacy" && cargo build --locked --offline)
      fixture="$work/$variant-fixture"
      cache="$work/$variant-cache"
      mkdir "$fixture"
      printf 'name = "csv_probe"\n' > "$fixture/legacy.toml"
      printf 'import csv\ndef main():\n    print(csv:parse_record("a,b"))\n' > "$fixture/main.hl"
      (cd "$fixture" && LEGACY_CACHE="$cache" "$checkout/legacy/target/debug/legacy" build main.hl -p prod -o csv-probe)
      set -- "$cache"/std/pkgs/csv/liblegacy_std_csv-*.rlib
      test "$#" -eq 1
      csv="$1"
      set -- "$cache"/std/runtime/liblegacy_runtime-*.rlib
      test "$#" -eq 1
      runtime="$1"
      rustc --edition 2024 -D warnings -C opt-level=0 "$root/verification/csv/benchmark.rs" \
        --extern "legacy_std_csv=$csv" --extern "legacy_runtime=$runtime" \
        -L "dependency=$(dirname "$csv")" -L "dependency=$(dirname "$runtime")" \
        -o "$work/$variant-bench"
    done
    for repetition in 1 2 3 4 5 6 7; do
      taskset -c 6 "$work/baseline-bench" parse 32
      taskset -c 6 "$work/current-bench" parse 32
      taskset -c 6 "$work/baseline-bench" copy 32
    done

Input is one quoted field: ä, supplementary-plane emoji, three-byte
Chinese scalar, e plus a combining mark, comma, doubled ASCII quote,
embedded CRLF, repeated 65,536 times. Encoded record: 1,114,114 UTF-8 bytes,
655,362 scalars; expected decoded field: 1,048,576 bytes. The field, encoded
input and reference value are constructed before measurement. Each parser
result is checked against the exact field before timing; a separate
allocation sample also checks the result and releases it. Timing includes
destruction of the returned value, uses black_box and three warm-ups.
Seven interleaved repetitions, each 32 calls. The global allocator's
counters are active only for a separate allocation sample, not the timings.

Measured 2026-12-27 on Linux 6.18.64 x86_64, virtual AMD EPYC 9V74,
9 exposed CPUs, pinned CPU 6; concurrent load from other builds was not
eliminated. rustc 1.101.0, cargo 1.101.0; Go 1.27.4 for comparison;
Legacy 0.0.2. Times are local observations, not CI performance gates.

| Operation | Median ms/call (min–max) | Median MiB/s (min–max) |
|---|---:|---:|
| Original parser | 61.45 (56.71–72.11) | 17.29 (14.73–18.74) |
| Cursor + direct field strings | 34.47 (29.41–46.85) | 30.82 (22.68–36.12) |
| Original input-copy expression alone | 10.87 (9.87–13.83) | 97.76 (76.85–107.67) |

Individual milliseconds/call, in the order measured:
- Original: 56.712, 62.088, 61.452, 68.850, 57.203, 72.111, 58.318.
- Cursor: 29.615, 42.838, 37.678, 32.115, 29.412, 34.469, 46.849.
- Isolated copy: 9.868, 10.834, 10.836, 12.650, 10.869, 12.822, 13.826.

Allocation counters repeated identically in all seven samples (bytes):

| Operation | Allocations | Reallocations | Cumulative requested | Peak live | Retained at result |
|---|---:|---:|---:|---:|---:|
| Original parser | 4 | 21 | 34,144,432 | 18,481,312 | 1,179,744 |
| Cursor + direct field strings | 2 | 17 | 2,097,240 | 1,048,672 | 1,048,672 |
| Isolated input copy | 1 | 2 | 15,597,680 | 8,912,960 | 8,912,960 |

The isolated List[Int] payload was 655,362 × 8 = 5,242,896 bytes, with
8,912,960 bytes actual capacity on this toolchain. Requested counts include
each new allocation/reallocation request size; peak live counts logical live
requested sizes, excluding prebuilt input/reference, RSS, allocator metadata
and any temporary allocator-internal duplication on realloc. These are not
process memory measurements. The complete-parser improvement reflects both
removal of the input list and direct field construction, not solely the old
input conversion. The isolated-copy measurement makes the old bridge's
additional costs separately visible.

Recommendation: keep the new cursor. Peak requested live memory in the full
parser fell by about 94%, and local median throughput improved about 1.78×
despite contention. Error positions remain scalar indices. It still builds
owned result strings and does not impose an output-size budget or provide
streaming, I/O or a returned view into caller-owned text.
