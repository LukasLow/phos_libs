# Stage 2b: borrowed bounded JSON writer

The writer must borrow the caller's raw JsonValue. Consuming an unchecked
raw tree and then relying on recursive destruction while rejecting depth
would be unsafe; cloning it is no better. The parser's hard depth 128
applies only to values it emits, not manually constructed raw values.

Actual Legacy traversal is iterative, with a bounded path of actual
child indices and a stack of metadata frames (container kind, count,
next child, optional order indices). Each visit resolves the borrowed
path from root at a narrow native boundary. It never keeps a borrowed
nested reference in a Legacy value, consumes the caller tree, or clones
a child. At most depth 128 is navigated; number of visits is bounded by
node and member limits. Complexity is O(nodes * depth + output bytes +
ordered key comparisons) rather than an uncontrolled recursive traversal.

Scalar strings reuse the existing escaping loop via a shared helper, after
an exact byte escape preflight (quotes, escapes, UTF-8 bytes) with subtraction
to avoid integer overflow. A narrow try_reserve_exact reserves the validated
token size; its failure maps to AllocationFailed. The old string codec
keeps its existing API and output framing. Number tokens reuse the existing strict grammar and
retain original spelling; NaN/Inf are invalid lexical inputs, but
syntactically valid exponents remain exact text even beyond machine
Float range. Names also checked. For objects, check member count/remaining
nodes/minimum output possibility before inspecting names, bound raw name
bytes and per-name size before inserting borrowed keys in an ordered
BTreeMap (native narrow boundary); duplicates rejected at the second
physical index. Sorted output orders by Rust str's UTF-8 order,
not RFC 8785. Unsorted uses original order. No copied keys or values for
sorting, just bounded index vectors.

Remaining output bytes checked before each append/escaping temporary
buffer. On failure no output returned; internal partial buffer remains
within the logical cap. Builder capacity and allocator metadata may
exceed logical bytes; this is not physical allocation or OOM recovery
guarantee. Pretty newline/indent size checked before writes; maximum
indent 8 and depth 128 avoid overflow. Raw user tree remains owned by
caller; writer failure does not consume, recursively drop or clone it.

## Actual reference checks

- 99 accepted documents from stage-2 fixture corpus. Independent Python
  stdlib JSON decoder preserves numeric tokens via callbacks and object
  insertion order via pair hook; the reference writer uses Python stdlib
  string serialization and explicit compact delimiters. Regenerate
  `legacy/tests/references/json_writer_expected.tsv` from root with
  `python3 verification/json/generate_writer_reference.py`. Expected
  compact and recursively sorted bytes are independently generated, not
  observed from Legacy.
- `GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off go run verification/json/compare_documents.go`
  separately confirmed all 99 input/compact/sorted trees with exact Number
  lexemes, order and value equality (Go strict UTF-8/duplicate wrapper).
  Existing 383 document cases continue passing. Legacy actual Dev/Prod
  writer matches all 99 compact and sorted byte references exactly, plus
  pretty output reparses and produces identical sorted bytes (297 checks
  per profile). Direct expected pretty example tests exact LF/indent/keys.
- Raw-invalid-number/duplicate/nested-invalid tests, output exact and
  one-byte-short checks (all C0 control escapes, UTF-8, compact and pretty),
  each writer cap, invalid indentation/limits, and repeated use of
  caller-owned raw deep value. Nonfinite numeric spellings rejected;
  finite conversion is separate from exact lexeme output.
- Actual generated Rust signature is `stringify(root: &JsonValue, ...)`;
  internal `inspect_writer_node(root: &JsonValue, path: &[i64], ...)`.
  Frames/indices move, no recursive clone/drop of raw tree. The native test checker rejects indexing the nested frame.order field from a reassigned index; use a narrow checked get/copy index helper rather than change the compiler or risk out-of-bounds. Full caller
  disposal behavior for arbitrary raw nesting is not claimed.

- A separate small valid nested-document fixture checks that member and name-byte caps reset per container, node count remains cumulative, a late `NameByteLimit(1)` retains its physical member index under both sort options, and a borrowed root is reusable after rejection. Exact 38-byte compact source-order and sorted outputs are checked in Dev and Prod with ordinary one-short limits; the nested array separately exercises its member cap. This does not add a full typed writer error path.

## Local allocation-only evidence, no timing

The committed writer at `b984448744a70867a6063dd22922eef15c87ce1b` supplies the optimized Prod rlib for `writer_allocation.rs`
using rustc opt-level=3, Rust/Cargo 1.101.0, Legacy0.0.2 Linux x86_64.
Inputs and expected strings prebuilt. One warmed checked call per case;
count allocator calls, reallocations and cumulative requested bytes (new
allocation sizes plus requests to realloc, not live/RSS/peak bytes).
Array of 1/32/512 identical objects, compact original/sorted orders;
both orders checked against exact expected strings. The archived draft predates the first committed writer.
No separate Git revision was recorded for it. Only the reserved version
is reproducible from this stage. Treat the draft column as historical
context and use [the matrix](MATRIX.md) for controlled comparisons.

| objects | output bytes | allocations unchanged | realloc before → after | requested bytes before → after |
|---:|---:|---:|---:|---:|
| 1 | 49 | 20 | 7 → 3 | 713 → 697 |
| 32 | 1537 | 516 | 136 → 8 | 16089 → 15577 |
| 512 | 24577 | 8196 | 2060 → 12 | 254169 → 245977 |

Both sort options gave identical counts. Output builder still grows and
per-token temporaries, frame order vectors and name indexes still allocate.
No general performance promise and no physical heap budget. Raw result
lines in [writer-allocation-results.csv](writer-allocation-results.csv).
Separate actual zero-allocation witness: caller prebuilt 1MiB raw string,
writer max_output_bytes=10, returns OutputLimit(10) before allocating token
or output and leaves caller string unchanged. Deep borrow witness:
16,384-level manually constructed raw nested array on 128KiB thread stack,
writer rejects DepthLimit(129), caller then disposes all 16,384 levels
iteratively. No recursion/drop of caller tree through writer, no stack
overflow in that witness.

Reproduce by building an import-json probe in Prod in a fresh
LEGACY_CACHE, linking exact JSON/runtime and dependent stdlib package
directories as in [document parser review](DOCUMENTS-REVIEW.md), compile
`verification/json/writer_allocation.rs` with `rustc --edition 2024 -D warnings -C opt-level=3`.
No isolated timing run in this stage. Future centralized perf baseline
should compare compact/pretty/sorted, output sizes, allocator bytes and
path-depth shape on consistent workload against explicit reference
contracts. Typed path APIs are covered by ACCESS-REVIEW.md; streaming remains separate.

## Error coverage and unresolved location contract (29 December 2026)

Review of the existing writer error type, registered Dev/Prod tests and
recorded results at f41b7528 (source layer unchanged on the next main
integration). Every deterministic public error category listed below has
explicit existing expected-value tests; the three defensive categories do
not have a deterministic ordinary public witness.

| Category | Existing registered evidence in `legacy/tests/json-port.rs` | Scope |
| --- | --- | --- |
| InvalidLimit, InvalidIndent | 606–648, 830–860, JSON Lines writer | Explicit options |
| OutputLimit(limit) | 606–648, 709–755, 755–830 | Exact byte cap and retained caller value |
| DepthLimit(depth), NodeLimit, MemberLimit | 606–648, 709–755, 1593–1636 | Ordinary nested and cumulative limits |
| StringByteLimit, NumberByteLimit | 606–648, 709–755, 1593–1636 | Local/value byte boundaries |
| NameByteLimit(member_index), DuplicateName(member_index) | 606–648, 709–755, 1593–1636 | Local physical member index, not its ancestor path |
| InvalidNumber(cause) | 606–648, 709–755, 830–860 | Typed cause relative to its number token |
| InvalidString(cause) | `stringify.hl`: defensive UTF-8 output conversion | No deterministic ordinary public witness |
| InvalidPath | `stringify.hl`: internal borrowed traversal/path/frame invariant | No deterministic ordinary public witness |
| AllocationFailed | `stringify.hl`: checked size/reservation | Allocator-dependent; no deterministic ordinary witness claimed |

Full nested writer error-path reporting remains an explicit separate TODO
pending an API decision. The current writer reports typed global caps,
local physical indices and relative causes. The typed path contract for
read access is implemented and reviewed in [ACCESS-REVIEW.md](ACCESS-REVIEW.md).
No new error variant or caller contract is introduced here. The completed
incremental interfaces are lexical reader/writer and explicit JSON Lines,
not general incremental document grammar, arbitrary I/O, allocator or raw
value lifetime guarantees.

External reference evidence remains selected and policy-specific: RFC 8259,
Go encoding/json with UseNumber and explicit strict comparison policy, Python
json with exact lexical hooks, selected pinned JSONTestSuite cases, and
Rust/C/libc, serde_json, Elixir/Odin comparisons in [NUMBERS-REVIEW.md](NUMBERS-REVIEW.md)
and [DOCUMENTS-REVIEW.md](DOCUMENTS-REVIEW.md). These do not assert default
library equivalence, full corpus conformance or universal performance.
