# JSON string-token review: external Unicode and allocation comparisons

The optional Go and Rust tools here are separate from Legacy's compiler and
normal tests. They use only their own standard libraries and do not require
any network service. The public JSON API and alpha status are unchanged.

The former native utf8_bytes bridge constructed an owned List[U8] by
calling value.as_bytes().to_vec(). The new native entry wrappers call the
same-file Legacy grammar functions with source.as_bytes()/value.as_bytes().
A read-only List[U8] parameter in the current Legacy importer lowers to
Rust &[u8], as observed in the generated Prod source:

    pub fn decode_bytes(data: &[u8]) -> Result<String, JsonErr>
    pub fn encode_bytes(source: &[u8]) -> Result<String, JsonErr>

That borrow is valid only for the call, never returned; the output List[U8]
is still owned and consumed by String::from_utf8 with its defensive UTF-8
error. There is no unsafe Rust and no full input copy. The Legacy grammar,
iteration, bounds checks, hex arithmetic, surrogate handling and error
positions are unchanged. Explicit Slice[U8] iteration was tried first but
the current ownership checker fails to infer the loop element's primitive
type, even with an explicit copy annotation on a U8 target. A direct native
per-byte Str cursor also passed the correctness tests, but needlessly
replaced the existing byte iteration. The already-supported borrowed List
parameter keeps the original logic and no-copy Rust ABI, without a compiler
change or a returned view.

## Go semantic reference

From the checkout root, with the local Go/Rust toolchains:

    unset LEGACY_STDLIB
    export GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
    work=$(mktemp -d)
    go run ./verification/json/compare.go -legacy > "$work/main.hl"
    printf 'name = "json_compare"\n' > "$work/legacy.toml"
    (cd legacy && cargo build --locked --offline)
    cli="$PWD/legacy/target/debug/legacy"
    for profile in dev prod; do
      (cd "$work" && LEGACY_CACHE="$work/cache" "$cli" run main.hl -p "$profile" > "$profile.out")
      go run ./verification/json/compare.go -verify "$work/$profile.out"
    done
    diff -u "$work/dev.out" "$work/prod.out"

The Go reference generates the exact Legacy inputs, using eight strings:
empty, ASCII, all C0 controls (including NUL), escaped quotes/backslash/slash,
mixed Unicode and combining marks, all UTF-8 width boundaries including
noncharacters and supplementary scalars, HTML-sensitive characters plus
U+2028/U+2029, and U+FFFD/BOM. It verifies Legacy's encoded token by Go
json.Unmarshal and compares decoded strings; Legacy decodes the Go default
token, Go SetEscapeHTML(false) token, an independent UTF-16-escaped token,
and one additionally slash-escaped token. Those 25 results are compared
as Unicode scalar arrays, not JSON escaping bytes. Observed: all eight
encodes and 25 decodes matched in both profiles.

Separate deliberate differences and errors, observed in both profiles:

| Case | Go encoding/json | Legacy |
|---|---|---|
| isolated high/low surrogate | U+FFFD, no error | InvalidSurrogate(1) |
| high surrogate + escaped A | U+FFFD + A, no error | InvalidSurrogate(7) |
| high + high | two U+FFFD, no error | InvalidSurrogate(7) |
| low + high | two U+FFFD, no error | InvalidSurrogate(1) |
| high + escaped LF | U+FFFD + LF, no error | InvalidSurrogate(1) |
| leading/trailing document spaces | accepted around token | ExpectedQuote(0) / TrailingInput(3) |
| trailing token | syntax error | TrailingInput(3) |
| invalid hex | syntax error | InvalidHex(5) |
| raw NUL | syntax error | RawControl(2) |

For the literal containing </script>& and U+2028/U+2029, Go's default output
escapes the HTML-sensitive characters as well as both separators.
SetEscapeHTML(false) preserves the HTML-sensitive characters but still
escapes U+2028/U+2029. Legacy preserves all those scalars; Go Unmarshal
produces the same decoded sequence from all three outputs. This does not
mean Legacy output is appropriate for embedding in HTML or JavaScript.
Invalid UTF-8 input bytes are not a case for Legacy's valid Str type; the
reference does not compare arbitrary invalid UTF-8 byte sequences. The core
tests independently verify exact escaping, surrogate and byte-offset errors,
including long strings in both Dev and Prod.

## Current Alpha evidence

See [versioned language and community decisions](LANGUAGES.md),
[reference provenance and ownership](DOCUMENTS-REVIEW.md) and the
[functional and quiet-run protocol](MATRIX.md). The current loader uses
opt-level 0 for Dev and 3 for Prod, with overflow checks in both. Each
profile needs a fresh package cache. The current matrix links runtime
and every generated dependency directory, including text, map and data:list.

## Historical allocation and local throughput probe

These two historical products were
`042a90a82b019d956902bc020d9fa560cc125c8a` (owned copy) and
`4ee564158ec85da6c4286f18f7111884e41380f4` (borrow). Their loaders
used debuginfo=0 with no opt-level for Prod. Reproduce that historical
setup only with opt-level=0 and the second revision's benchmark.rs.
Use Bash on a quiet machine and choose an allowed CPU in the loop.

    set -euo pipefail
    unset LEGACY_STDLIB
    work=$(mktemp -d)
    export CARGO_INCREMENTAL=0
    for variant in baseline current; do
      if [ "$variant" = baseline ]; then
        revision=042a90a82b019d956902bc020d9fa560cc125c8a
      else
        revision=4ee564158ec85da6c4286f18f7111884e41380f4
      fi
      checkout="$work/$variant"
      mkdir "$checkout"
      git archive "$revision" | tar -xf - -C "$checkout"
      export CARGO_TARGET_DIR="$work/$variant-target"
      export CARGO_BUILD_BUILD_DIR="$work/$variant-build"
      (cd "$checkout/legacy" && cargo build --locked --offline)
      fixture="$work/$variant-fixture"
      cache="$work/$variant-cache"
      mkdir "$fixture"
      printf 'name = "json_probe"\n' > "$fixture/legacy.toml"
      printf 'import json\ndef main():\n    print(json:encode_string("probe"))\n' > "$fixture/main.hl"
      (cd "$fixture" && LEGACY_CACHE="$cache" "$CARGO_TARGET_DIR/debug/legacy" build main.hl -p prod -o json-probe)
      json=("$cache"/std/pkgs/json/liblegacy_std_json-*.rlib)
      runtime=("$cache"/std/runtime/liblegacy_runtime-*.rlib)
      test "${#json[@]}" -eq 1
      test "${#runtime[@]}" -eq 1
      deps=(-L "dependency=$cache/std/runtime")
      for dir in "$cache"/std/pkgs/*; do deps+=(-L "dependency=$dir"); done
      git show 4ee564158ec85da6c4286f18f7111884e41380f4:verification/json/benchmark.rs > "$work/benchmark.rs"
      rustc --edition 2024 -D warnings -C opt-level=0 "$work/benchmark.rs" \
        --extern "legacy_std_json=${json[0]}" --extern "legacy_runtime=${runtime[0]}" \
        "${deps[@]}" -o "$work/$variant-bench"
    done
    for repetition in 1 2 3 4 5 6 7; do
      for shape in ascii escapes; do
        for operation in encode decode; do
          if [ $((repetition % 2)) -eq 1 ]; then
            variants='baseline current'
          else
            variants='current baseline'
          fi
          for variant in $variants; do
            taskset -c 6 "$work/$variant-bench" "$shape" "$operation" codec 8
          done
          taskset -c 6 "$work/baseline-bench" "$shape" "$operation" copy 64
        done
      done
    done

Inputs are built outside measurement:
- ASCII: abcXYZ0123456789 repeated 65,536 times.
- Escape-heavy: a, quote, backslash, LF, CR, TAB, NUL, emoji and <&,
  repeated 32,768 times. The decode input intentionally includes BMP and
  surrogate-pair Unicode escapes, whereas the encode expectation uses the
  minimal valid Legacy escapes.

Each codec's exact expected output is independently checked before timing
and in its allocation sample. Each copy is also checked against the exact
input bytes. Three warm-ups, seven interleaved repetitions, alternating
codec order, eight codec calls or 64 copy calls per repetition. Timing
includes dropping the result, uses black_box, and allocation accounting is
disabled during timing (one separate, checked allocation sample per run).
Logical peak live bytes exclude prebuilt input/reference, RSS, allocator
metadata and temporary allocator-internal duplication on realloc.
Cumulative requested bytes count allocations and all requested realloc sizes.

Observed 2026-12-27 on Linux 6.18.64 x86_64, virtual AMD EPYC 9V74,
9 exposed CPUs, pinned CPU 6, with concurrent build load not eliminated.
rustc/cargo 1.101.0, Go 1.27.4, Legacy 0.0.2. These are local observations,
not CI performance gates or guaranteed optimized-release speedups.

| Shape | Operation | Input bytes | Output bytes |
|---|---|---:|---:|
| ascii | encode | 1,048,576 | 1,048,578 |
| ascii | decode | 1,048,578 | 1,048,576 |
| escapes | encode | 425,984 | 753,666 |
| escapes | decode | 1,310,722 | 425,984 |

| Shape | Operation | Variant | Median ms/call (min–max) | Median MiB/s (min–max) |
|---|---|---|---:|---:|
| ascii | encode | Original | 8.476 (7.637–9.148) | 117.98 (109.32–130.95) |
| ascii | encode | Borrow | 6.599 (5.807–7.771) | 151.54 (128.68–172.19) |
| ascii | encode | Isolated copy | 0.026 (0.023–0.044) | 38019.99 (22665.56–43921.81) |
| ascii | decode | Original | 42.546 (37.650–83.174) | 23.50 (12.02–26.56) |
| ascii | decode | Borrow | 38.678 (33.754–83.946) | 25.85 (11.91–29.63) |
| ascii | decode | Isolated copy | 0.026 (0.024–0.036) | 39063.77 (27695.79–42411.40) |
| escapes | encode | Original | 8.107 (6.752–8.706) | 50.11 (46.66–60.17) |
| escapes | encode | Borrow | 6.278 (5.998–7.113) | 64.71 (57.11–67.73) |
| escapes | encode | Isolated copy | 0.009 (0.009–0.012) | 43354.43 (33597.63–47582.45) |
| escapes | decode | Original | 111.387 (66.402–130.971) | 11.22 (9.54–18.82) |
| escapes | decode | Borrow | 65.031 (61.602–75.227) | 19.22 (16.62–20.29) |
| escapes | decode | Isolated copy | 0.032 (0.028–0.039) | 39629.37 (32403.85–44196.25) |

Per-call nanoseconds per repetition, in measurement order:
- ascii encode, Original: 9147855, 9147346, 8475811, 8626912, 7845336, 8470320, 7636650.
- ascii encode, Borrow: 5807392, 6341381, 6435163, 7026824, 7771310, 6598800, 7570975.
- ascii encode, Isolated copy: 22840, 26640, 22768, 28636, 44120, 26302, 25707.
- ascii decode, Original: 42545719, 83173629, 38668923, 46513083, 44334156, 39228924, 37650236.
- ascii decode, Borrow: 41782979, 36588792, 38678478, 40285330, 33754421, 83945570, 37215451.
- ascii decode, Isolated copy: 23579, 25178, 29841, 25599, 25791, 25307, 36107.
- escapes encode, Original: 8228061, 6751567, 8141248, 8705874, 7638370, 8106737, 7477468.
- escapes encode, Borrow: 6025862, 5997940, 7113418, 6924448, 6510729, 6278017, 6085102.
- escapes encode, Isolated copy: 10610, 12092, 8538, 8943, 9370, 9656, 8840.
- escapes decode, Original: 115445491, 99782712, 112364866, 111387317, 66402252, 130971418, 88420317.
- escapes decode, Borrow: 65031005, 64763985, 70507460, 63838661, 75226762, 61601627, 69343341.
- escapes decode, Isolated copy: 31092, 35881, 36524, 31542, 30870, 28283, 38576.

Allocated requested byte counts were identical in all seven allocation samples:

| Shape | Operation | Variant | Allocations | Reallocations | Cumulative requested bytes | Peak live bytes | Retained bytes |
|---|---|---|---:|---:|---:|---:|---:|
| ascii | encode | Original | 2 | 19 | 5,242,873 | 3,145,728 | 2,097,152 |
| ascii | encode | Borrow | 1 | 19 | 4,194,297 | 2,097,152 | 2,097,152 |
| ascii | encode | Isolated copy | 1 | 0 | 1,048,576 | 1,048,576 | 1,048,576 |
| ascii | decode | Original | 2 | 17 | 3,145,722 | 2,097,154 | 1,048,576 |
| ascii | decode | Borrow | 1 | 17 | 2,097,144 | 1,048,576 | 1,048,576 |
| ascii | decode | Isolated copy | 1 | 0 | 1,048,578 | 1,048,578 | 1,048,578 |
| escapes | encode | Original | 2 | 18 | 2,523,129 | 1,474,560 | 1,048,576 |
| escapes | encode | Borrow | 1 | 18 | 2,097,145 | 1,048,576 | 1,048,576 |
| escapes | encode | Isolated copy | 1 | 0 | 425,984 | 425,984 | 425,984 |
| escapes | decode | Original | 2 | 16 | 2,359,290 | 1,835,010 | 524,288 |
| escapes | decode | Borrow | 1 | 16 | 1,048,568 | 524,288 | 524,288 |
| escapes | decode | Isolated copy | 1 | 0 | 1,310,722 | 1,310,722 | 1,310,722 |

The isolated byte vector capacity equals its input length in all four cases.
The borrow removes exactly one allocation and the full input length in
cumulative requested and peak live bytes; output allocations and retained
capacity are unchanged. The isolated copy is fast (tens of microseconds on
this cache-hot machine), so the higher observed complete-codec median
throughput cannot be attributed solely to eliminating that copy; decode
samples in particular vary considerably with VM load. Keep the borrow for
its exact memory improvement and unchanged grammar. It still allocates an
owned output and provides no streaming or output-size budget.
