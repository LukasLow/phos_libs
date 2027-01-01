# Stage 2a: bounded strict single-document parsing

Builds on stage 1. No compiler edits, external dependencies or provider
capabilities. Actual public exports `parse(Str, JsonLimits)` and
`parse_bytes(List[U8], JsonLimits)` lend input once. Raw byte validation uses
Rust std UTF-8, no copy; bounded string and number ranges are lent into
existing Legacy token grammars, not a second grammar implementation.
Offsets rebase token-relative errors. Number text is allocated only after
a successful strict number check. String output is allocated only after
encoded token/interior caps; decoded bytes do not exceed encoded interior.

An explicit iterative frame stack retains one parent for each open
container and a synthetic root; a token transition either pushes a child,
adds a value/key, changes delimiter state or closes a frame and transfers
its owned values to its parent. There is no recursive parse call.
The parser and writer use `data:list`'s `list:pop` to move frames and path
entries out of owned stacks. Legacy translates None into UnexpectedToken
at the current offset or InvalidPath. Empty stacks have embedded tests.
A narrow Rust boundary still moves fields from frames and tokens. Generated code
uses `stack.push(frame)` and `parse_bytes(data: &[u8], limits: &JsonLimits)`;
no recursive tree clone when transferring frames. Name duplication is
checked as soon as the decoded key is read, using the existing std:map
(ordered tree) on that object. The parser keeps insertion order, rejects
equal decoded keys, does not normalize Unicode. Key copies in the map
are bounded by input length and dropped when a frame closes.

Internal scanner/frame helper modules that weren't __init__ exports were
tried first; exact compiler emitted E0432/E0433 for unresolved sibling
modules. Grouped them with the parser implementation rather than export
internal symbols or change the compiler. Actual Dev/Prod and reference
tests verify this arrangement. The checked raw object helper and stage-1
string/number exports are unchanged.

## Resource contract

- Input cap precedes the complete UTF-8 check (a later invalid UTF-8
  byte can therefore win over an earlier syntax error); no unbounded
  caller input is silently accepted. Callers must choose practical caps.
- Tokens count punctuation, keys and values; whitespace remains
  constrained by input. Before next payload allocation: token count,
  applicable container member capacity and depth; scanner checks full
  token bytes, additionally encoded string interiors. Input strings
  already allocated by callers are not created by this parser.
- Logical allocated structure is O(tokens + input + depth): total nodes,
  total member names, decoded text and exact number lexemes bounded as
  above; the name index duplicates at most input-sized logical key bytes.
  Vec/Map capacities/metadata, allocator behavior, interop overhead and
  inability to recover an OOM are not a hard physical-byte limit. No
  writer/output-buffer allocation or streaming yet.
- Mandatory hard depth 128 also bounds recursive Drop on success/failure;
  user-constructed raw recursive values outside parser have no such proof.
  Budget exhaustion may be returned before a grammar error. For a closed
  malformed string the token grammar gives precise source offsets; an
  unclosed token can report its EOF before validating inner escapes.
- On completion only whitespace may follow root; errors return no partial
  tree. No resynchronization, multiple docs, BOM, comments or JSON Lines.
  No reader/writer/chunk-boundary claim.

## Independent references and corpus provenance

Same official source comparisons as [stage 1](NUMBERS-REVIEW.md).
Go encoding/json decoder UseNumber and Python json parse callbacks
preserve number lexemes. Reference wrappers deliberately enforce strict
raw UTF-8 and duplicate-key rejection (Go Token/name set and Python
object_pairs_hook) instead of letting map overwrite or invalid raw UTF-8
replacement hide policy failures. They independently check exact nested
semantic witness (source order, number text, bool/null/Unicode).
Legacy additionally rejects isolated/unpaired escaped surrogates; this
deliberate policy is verified by Legacy tests, not asserted to be Go/Python
defaults.

- 23 selected bytes from [JSONTestSuite commit 1ef36fa01286573e846ac449e8683f8833c5b26a](https://github.com/nst/JSONTestSuite/tree/1ef36fa01286573e846ac449e8683f8833c5b26a/test_parsing),
  actual files read by pinned GitHub ref, names and exact hex bytes saved
  in `legacy/tests/references/json_documents_jts.tsv`. MIT license and
  attribution in adjacent JSONTestSuite-LICENSE.txt. No test-suite
  runtime dependency or network use in tests. Seven y_ accepted, 15 n_
  rejected, one y_object_duplicated_key deliberately rejected by strict
  duplicate policy (RFC 8259 §4 recommends unique names, not mandatory).
  No comprehensive JSONTestSuite compliance claim.
- 360 synthetic deterministic rows (seed 8259, 80 generated valid values
  with whitespace, truncation and extra-document variants, plus 120 short
  random candidate strings); regeneration script `generate_documents.py`
  and exact bytes/expected outcomes in adjacent generated TSV. Each
  independent reference rechecks all 383 rows, actual Legacy Dev/Prod
  tests consume the same bytes. Document semantic witness and more
  exact-position/budget tests include escaped duplicate keys, composed /
  decomposed names kept distinct, signed big-number lexeme, malformed
  nesting, lexical and Unicode errors, EOF, raw invalid byte, every
  budget boundary, 128-level success and 129-level failure. Synthetic
  only; no external data.

From checkout root:
```
GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off go run verification/json/compare_documents.go
python3 verification/json/compare_documents.py
```

Both matched all 383 document rows and the nested semantic witness.


### Byte identity and negative positions (30 December 2026)

Two original TSV entries had replacement characters instead of E5.
Before repair, the stronger test observed UnexpectedToken(1) and
InvalidString(4, InvalidHex(3)). The restored inputs are `5b61e55d` and
`5b225c75e5225d`. Both profiles must now report InvalidUtf8(2) and
InvalidUtf8(4) from those rows. To repeat the independent check from the
root, compare the Git blob header plus raw bytes for every distinct file
against the complete pinned tree. This optional origin check needs gh.
All product tests run offline.

```sh
gh api 'repos/nst/JSONTestSuite/git/trees/1ef36fa01286573e846ac449e8683f8833c5b26a?recursive=1' |
  python3 verification/json/check_jts_blobs.py
export GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
go run verification/json/compare_documents.go
python3 verification/json/compare_documents.py
go run verification/json/compare_jts_healthy.go
python3 verification/json/compare_jts_healthy.py
```

All 37 blobs matched. Go and Python confirmed both groups (383 including
synthetic cases, then 14 healthy). The registered negative tests split
six malformed byte sources at every boundary, including CRLF, inside a
multibyte scalar, after a backslash and before EOF. For
`"é"\r\n["\q"]` the second line starts at 6. The bad escape is at
absolute 9, document-relative 3 and token-relative 2. A record retry
repeats the error. A failed feed rejects subsequent input and finish,
while EOF itself consumes the reader.

### Incremental native boundary

Legacy validates state, frames numbers/keywords/strings/punctuation,
tracks escapes, applies budgets and rebases lexer errors. The accepted
byte cap is checked before number lookahead. Emitting a number may leave
the delimiter to the caller. The opening quote and an unescaped closing
quote are outside the string budget. Token size is checked first.
A completed token consumes its own raw buffer and moves the decoded
payload. The only reader bridge uses Vec::try_reserve and push because
ordinary List.append cannot return AllocationFailed.

Both lexical writers call the Legacy prepare_token function. It determines
whether a gap is needed, deducts that byte before invoking the existing
codec, and preserves the aggregate output limit or the failing token index.
The sequence checks total token count first. The fragment writer commits
only after successful encoding and optional prefix insertion. Two native
buffer operations remain for fallible String reservation with append or
in-place prefix insertion. Ordinary concatenation and the text builder do
not expose equivalent allocation failures. Generated calls iterate over
borrowed slices and move the fragment body. These operations do not add a
public type or export. Codecs retain their existing UTF-8 conversion and
borrowed byte-range bridges.

## Historical parser measurement

The archived stage at `5f07ccf41614de5cb34290feecbada85c9d0be70` linked the optimized Prod Legacy stdlib rlib through
`benchmark_documents.rs` with rustc opt-level=3; Go baseline
`benchmark_documents.go` decodes into []map[string]any using UseNumber and
checks EOF and exact integer lexeme. Both benchmark constructors prebuild
identical positive JSON documents (array of objects with string, number,
bool), verify size and representative decoded exact number and discard
the owned value each call. Go baseline does not provide equivalent
duplicate rejection or caller token/member limits, and uses different
object representation. This is a comparable workload, not equivalent API.

Five alternating-order runs, Linux x86_64 virtual CPU (not pinned;
concurrent build activity), rustc/Cargo 1.101.0, Go 1.27.4, Legacy 0.0.2.
Three warmups, 10000 / 500 / 30 calls for 1 / 32 / 512 objects. Legacy
reported a separate checked call but also updated atomic counters
during timing. This biases that historical comparison. Go
AllocsPerRun(30) counts allocations per call. Absolute allocator bytes,
RSS and peak memory not measured. Raw samples in
[document-parse-results-2026-12-27.csv](document-parse-results-2026-12-27.csv).
Median (min–max) ns/call:

| objects | bytes | Legacy | Go | Legacy alloc/realloc | Go alloc |
|---:|---:|---:|---:|---:|---:|
| 1 | 49 | 1469.75 (1305.51–3028.37) | 5149.01 (2673.76–7501.88) | 14/0 | 20 |
| 32 | 1537 | 44313.82 (39391.67–51193.24) | 123187.54 (45653.00–145358.17) | 355/3 | 371 |
| 512 | 24577 | 719172.57 (683133.77–752663.83) | 1659807.03 (550621.43–1927188.37) | 5635/7 | 5659 |

Spread is substantial, and this workload does not establish a general
speed advantage, exact memory parity or streaming/writer performance.
For the historical CSV use both harnesses from the pinned stage above.
For current measurements see [the separate builds](MATRIX.md).

## Ordinary incremental lexical interoperability fixture

The two incremental APIs bridge three complete, ordinary documents:
a nested UTF-8 object with an exact exponent lexeme, a small array with
escaped punctuation and a supplementary scalar, and a numeric root
completed only by EOF. The registered integration fixture has explicit
token kinds, decoded values, absolute byte spans and expected compact
output. It feeds bytewise and two irregular chunk schedules; the
bytewise nested fixture requires a number event with zero consumed
bytes before re-submitting the same delimiter suffix. Both cursors are
consumed before joining the caller-owned output fragments. The full
document parser/writer separately checks the reconstructed text, not
the lexical cursors themselves. The reader handbook example is also a
registered fixture.

Independent ordinary semantic / number-spelling reference:
```sh
python3 verification/json/compare_incremental_healthy.py
```

This selected fixture intentionally makes no claim about invalid input,
a general canonical JSON format, document grammar in lexical streams,
IO sinks, an arbitrary raw-tree lifecycle, or physical allocator bounds.

## Additional healthy JSONTestSuite subset

A separate 14-row, valid-only fixture extends the original selected
corpus without changing its historical rows. All additional source bytes
are distinct from both previous selected and generated documents.
The original filenames and Git blob IDs in
`legacy/tests/references/json_documents_jts_healthy.tsv`
identify exact upstream bytes from [the same pinned JSONTestSuite
commit](https://github.com/nst/JSONTestSuite/tree/1ef36fa01286573e846ac449e8683f8833c5b26a/test_parsing).
The adjacent `JSONTestSuite-LICENSE.txt` supplies the existing MIT
attribution. Column order: filename, Git blob ID, source bytes as hex,
independent expected compact bytes as hex. Only selected ordinary
healthy `y_` files (2–22 bytes each): empty array, whitespace,
object fields including empty name, exponent signs/case, scalar roots,
Greek pi, escaped 1/2/3-byte scalar sequence, and a valid supplementary
musical symbol. No negative or oversized examples are added.

The Python reference verifies the exact source blob identity, recomputes
compact text with number lexemes and object insertion order retained, and
checks the compact bytes. Go independently decodes both source and
expected compact bytes with `Decoder.UseNumber` and explicit EOF and
compares values and exact number lexemes. The Go comparison is semantic,
not a serialization-byte or arbitrary map-order equivalence claim.
The registered Legacy fixture checks exact compact bytes and pretty
reparse to the same compact bytes via the public document parser/writer
in Dev and Prod.

```sh
python3 verification/json/compare_jts_healthy.py
GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off go run verification/json/compare_jts_healthy.go
```

This additional healthy subset is not a full JSONTestSuite run, a
complete interoperability claim, or evidence about lexical cursor
chunking, error priority, or physical allocation limits.
