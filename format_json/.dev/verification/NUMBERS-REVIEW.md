# Stage 1: raw value representation, number token and checked object

Source comparison, 2026-12-27 (no dependencies imported):

- [RFC 8259 §4, §6, §9](https://www.rfc-editor.org/rfc/rfc8259.html): strict decimal grammar; implementations may set numeric precision/range and input limits; duplicate object names interoperate poorly. A syntactically valid arbitrary-length (within explicit caller budget) number is not equivalent to a representable machine float. Preserve its lexeme; reject duplicates in checked construction, later parsing and writing.
- [Go encoding/json](https://pkg.go.dev/encoding/json): Decoder.UseNumber/Number preserve literal spelling and allow explicit Int64/Float64 conversion; ordinary decode into interface uses float64 instead. Strict token APIs reject document whitespace unlike Go's document decoder; reference uses exact Number spelling and EOF to align.
- [Python json](https://docs.python.org/3/library/json.html): parse_int/parse_float callbacks can preserve spelling; parse_constant must explicitly reject NaN/Infinity, defaults allow them. object_pairs_hook can preserve duplicate ordering before a policy decision. Avoid implicit conversion and last-key-wins.
- [Rust std f64](https://doc.rust-lang.org/std/primitive.f64.html): FromStr implements rounded binary floating conversion with a broader grammar; is_finite checks result. Native primitives only after Legacy grammar, I64 FromStr handles range. Rust's std does not ship a JSON codec; community [serde_json Number](https://docs.rs/serde_json/latest/serde_json/struct.Number.html) supports checked machine conversions but needs arbitrary_precision for wider integer representations; no crate dependency added.
- [GNU Coreutils / C strtod](https://www.gnu.org/software/coreutils/manual/html_node/Floating-point.html) discusses locale/hex/NaN/Inf numeric inputs; plain libc conversion is not JSON lexical validation. Legacy uses Rust std instead, no new platform requirement.
- [Elixir JSON](https://elixir.hexdocs.pm/JSON.html): Number maps to integer/float; offsets for malformed encodings. Legacy does not implicitly discard numeric spelling or force a machine number.
- [Odin core:encoding/json](https://pkg.odin-lang.org/core/encoding/json/): union uses i64/f64; explicit specification selection (default JSON5), MAX_DEPTH and a separate number validator; is_valid does not check duplicates. Legacy explicitly chooses RFC strict token grammar and a checked construction policy; global depth still an implementation gate.
- [JSONTestSuite](https://github.com/nst/JSONTestSuite) separates expected accept/reject/implementation-defined complete documents. The number-token corpus here is independent and deliberately exact-token, not full JSONTestSuite coverage. Future bounded document parser must run y/n/i cases, record i choices and actual configured limits.

## Executed independent tests

From checkout root:
```
GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off go run verification/json/compare_numbers.go
python3 verification/json/compare_numbers.py
```

Both match all 53 rows from `legacy/tests/references/json_numbers.tsv`
with their own standard JSON parsers and preserved exact number lexemes.
Legacy tests the same rows plus integer boundaries, finite conversion,
rounded underflow/signed zero, 8192-digit exact token/budget edge,
recursive mixed values including large exact lexemes and ownership,
object order and duplicate/name-byte/member/invalid-limit cases, in
actual Dev and Prod. Error offsets are independently specified in the
corpus from RFC grammar, not inherited from Go/Python different errors.
Existing Unicode/string tests remain unchanged.

A public tagged recursive sum type works through real std:json imports with
owned List payloads. Raw enum constructors may contain unvalidated numeric
text, duplicate members and arbitrary depth. They are data, not a proof of
valid JSON. The checked constructor handles one level only and preserves
original member order; uses `std:map` BTreeMap and copied dekoded names (no
new external dependency). Name byte budget uses subtraction before copying,
bounded members and names, no nested value cloning or traversal. Exact
string equality without Unicode normalization; the second duplicate index
is reported. A later parser must impose depth/member/string/token limits
before allocating and validate decoded names as encountered; merely applying
the constructor after allocating an unbounded member vector is insufficient.
A later writer must validate raw values including nested contents and output
limits. Stack/drop behavior for arbitrarily deep manually constructed raw
trees is not claimed bounded.

Number grammar borrows UTF-8 input into iterative Legacy code, checks byte
budget before scanning, no complete input or output allocation. Machine
conversion is separate and narrow Rust std primitive parsing, not grammar.
Explicit binary64 conversion can round finite values, underflow to signed
zero; no exact-float promise. The original source lexeme is still available
for future stringify. No full document parser, stream, path access,
stringification or end-to-end performance claim in this stage. Subsequent
stage should measure actual cold/warm scanner and bounded full-document
parser/renderer allocation and throughput against Go, not infer either
from existing string-token numbers.

## Historical scanner-only measurement

Stage `21fae191df50a11dac80c3e2fa3df80b41d36c63` linked its optimized Prod JSON rlib to
`benchmark_numbers.rs` with rustc opt-level=3; `benchmark_numbers.go`
compares only positive all-digit inputs with Go json.Valid, which is a
complete-document boolean validator rather than exact-token typed-offset API.
No baseline existed before this addition. Raw five alternating-order samples
in [number-scan-results-2026-12-27.csv](number-scan-results-2026-12-27.csv).
Rust/Cargo 1.101.0, Go 1.27.4, Legacy 0.0.2 on Linux x86_64 virtual CPU
with concurrent build contention (not CPU-pinned). Three warmups, 100000 /
50000 / 2000 calls for 1 / 32 / 8192 bytes. Input prebuilt. Measurements
include success checks; Rust counts allocator invocations for a separate
single call, Go AllocsPerRun(100). Both observed zero allocation calls;
Rust zero reallocations for all fifteen samples. Go reallocation counters
not exposed by that harness. Median (min–max), ns/call:

| bytes | Legacy validate_number | Go json.Valid |
|---:|---:|---:|
| 1 | 11.07 (10.48–12.07) | 169.21 (74.74–174.12) |
| 32 | 82.50 (62.45–160.41) | 206.06 (118.97–266.09) |
| 8192 | 33064.92 (16833.88–44407.54) | 22810.81 (16953.49–32487.04) |

There is a long-token median gap in favor of Go; spread is large and workload
not pinned. This is not a throughput or language-performance guarantee. Keep
the safe linear scanner and compare a single state-machine cursor under
controlled load in the next document-parser stage before optimizing. Full
JSON parser quality/performance remains unmeasured.

Use both harnesses and the CLI from that exact stage to reproduce the
historical CSV. The original Rust counter was linked even during timing.
The standalone scanner now omits counters. The [current matrix](MATRIX.md)
separates builds and checks the 8192-digit input independently.
