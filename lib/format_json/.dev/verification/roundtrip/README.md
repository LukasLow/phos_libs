# Healthy JSON document roundtrip: time and allocation requests

Measured on 29 December 2026 from compiler/library commit
`3fdc1af9eb9cb8ac026e92d187a7dce677a61009` (base
`96532aee4a998435e9d601c1ddc23bd7cfd26424`). These are optional
local evidence fixtures, not a product Build/Test dependency.
The parser and writer implementations are unchanged.

## Comparable ordinary work

Three small complete JSON documents with insignificant whitespace:
an object with ASCII keys and a UTF-8 city name; a mixed array with
strings, numbers, boolean/null and a small object; a nested object
with a city and two labelled items. The exact texts, decoded values
and expected compact outputs are in the raw archive. Their compact
UTF-8 lengths are 69, 53 and 110 bytes (232 per group).
All object keys are ordinary ASCII, already sorted in the inputs.
No malformed inputs, unusual numeric spellings or external data.

Legacy uses the public bounded `json:parse(Str, JsonLimits)` and
`json:stringify(JsonValue, JsonWriteLimits, JsonWriteOptions)`
with parse limits `(512,8,128,128,128,16)`, write limits
`(512,8,128,16,128,128,128)`, compact output (indent 0) and
`sort_keys=true`. Each caller-owned input string, both limit objects,
and the options object exist before the loop. Each roundtrip parses
one document into an owned tree and writes its borrowed value.
The digested output is a new complete string, not an already prepared
reference string; parser/writer errors fail the run.

The standalone Go reference uses `encoding/json.Decoder` with
`UseNumber`, checks that the next decode returns EOF, then
`json.Marshal`. The chosen ordinary number lexemes (integers and
the exactly representable decimal fractions 12.5 and 0.125)
and key/escaping policies give the same compact UTF-8 output here.
Python independently computes decoded values and the compact
UTF-8 output with `json.loads` and `json.dumps(ensure_ascii=False,
sort_keys=True, separators=(",", ":"), allow_nan=False)`.
This is **not** a general numeric, escaping or canonical-JSON
equivalence claim; the Legacy writer preserves number text and defines
its own UTF-8 key order, not RFC 8785. The Go reference does not implement
Legacy's explicit token/member/depth/output budgets or duplicate-key
policy, and the fixture does not test those differing contracts.
No allocation or object-lifetime equivalence between the runtimes.

Before the timed processes, each engine actually roundtripped
every individual document and printed its compact result.
The nine Dev/Prod/Go byte outputs and decoded values matched the
independent Python oracle exactly. These individual witnesses
are untimed and archived in full.

## Actual E2E timing

Linux x86_64, kernel 6.18.64, Rust 1.101.0, Go 1.27.4,
Legacy 0.0.2-WIP at the exact commit above. CPU pin via taskset
to logical CPU 0, Go GOMAXPROCS=1. The shared machine is
not an exclusive CPU resource. A prior 100-round pilot completed
the same ordinary fixture and confirmed the selected moderate
scale. The final run is 1,000 rounds of the three documents,
3,000 parse+stringify operations per process, one warm-up per
engine/profile and three rotating measurement rounds:
Dev/Prod/Go, Prod/Go/Dev, Go/Dev/Prod.

All produced UTF-8 bytes are folded in order into a rolling
digest `(digest * 131 + byte) % 1000000007`, initial zero.
The program prints the digest, number of documents, and total
output bytes: **755961811 3000 232000**, independently expected
and verified in every run. The whole process (start, setup, parsing,
writing, output-byte fold and one end output) is measured;
compilation/linking and separate direct witnesses are excluded.
The Legacy fold uses public byte access, the Go fold uses its byte
slice. This is not an isolated parser or writer microbenchmark.
The executable is prebuilt; OS caches are not reset.

| Engine / profile | median ms | min–max ms |
|---|---:|---:|
| dev | 110.821 | 105.484–119.005 |
| prod | 21.157 | 17.417–23.623 |
| go | 34.084 | 27.008–34.920 |

All three warm-ups and nine timed processes passed the exact
digest/count oracle. In this fixed shared-machine run, Prod's
median was lower and Dev's higher than the Go reference median;
that is an observed whole-workload result, **not** a general speed
claim or comparable per-token budget enforcement. The different
runtime lifetimes, memory management, checks, output iteration and
the small process-start overhead matter. No timing threshold
is a test requirement.

## Separate calibrated allocation-request counts

Time measurements above use no allocation instrumentation.
A separately built **local** version of the same Legacy program
adds the existing [System allocator counter](../../../../text_diff/.dev/references/text_diff/allocations.rs)
and a reset after the three input strings, limits, options,
and scalar counters have been initialized. It snapshots before
the final print. Counted region: the entire 3,000-document
parse+stringify+output-fold loop, not parsing or writing
in isolation. Input setup and final output are outside the
region; allocations during parsing/writing and any caller-side
loop work are inside it. The temporary output strings and trees
remain ordinary owned values with their usual lifetimes. No
instrumentation is attached to other processes.

The counter forwards operations to Rust `System` and counts
observed `alloc`, `alloc_zeroed`, and `realloc` requests plus
their requested byte sizes (the replacement size for realloc,
not the increment). Deallocation, C-/OS-internal allocations,
stack, peak/live memory, RSS, and physical pages are not measured.
No Go allocation count and no allocation/timing equivalence claim.
Input size and the API's logical budget limits do not bound the
cumulative requested bytes reported by this counter.

Positive control: a separate local executable grows an integer list
to 32 entries after reset, reports length 32 and sum 496. Both
Dev and Prod observed 4 requests / 480 requested bytes in that
window. The counted E2E executable was then run three times
per profile, six actual counted processes, all with the same
verified output `755961811 3000 232000`.

| Profile | requests in full workload | cumulative requested bytes |
|---|---:|---:|
| Dev | 194,000 | 9,400,000 |
| Prod | 194,000 | 9,400,000 |

All three runs in each profile produced the same counts.
Across this mixed fixture that corresponds to about 64.7 requests
and 3,133 requested bytes per completed document on average,
not a worst case or proof of a specific internal allocation site.
No counted-run time is reported. The previous historical parser-only
and writer-only measurements in [DOCUMENTS-REVIEW.md](../DOCUMENTS-REVIEW.md)
and [WRITER-REVIEW.md](../WRITER-REVIEW.md) remain separate context,
not controlled before/after comparisons.

## Reproduction

[measure.py](../../legacy/verification/roundtrip/measure.py) generates the Legacy fixtures and independent
Python oracle; [reference.go](reference.go) is the Go reference.
[Final unmodified raw data](results-2026-12-29.json) records the exact
documents/individual outputs, tool and source/binary hashes, every
warm-up and measured row, both calibration controls, all six counted
runs, and explicit limits. The script uses a new local build cache.
Local Python/Rust/Go tooling is required, with no network download
or new product dependency.

Build the debug CLI from the exact product commit above with Rust
1.101.0 in a separate checkout, then run this evidence script in
the benchmark checkout at `191e9eef459cadcc8773af0873297ea45b5fc536`
(the two drivers first landed in `f1713167ffdddd70e815961e216dceb83342d959`).
This historical experiment predates the incremental reader. See the
[current matrix](../MATRIX.md) for separate Go memory observations and
the comparison against the pre-correction product.

```sh
python3 verification/json/roundtrip/measure.py \
  --legacy /path/to/exact/legacy-cli \
  --go "$(command -v go)" \
  --product-commit 3fdc1af9eb9cb8ac026e92d187a7dce677a61009 \
  --cpu 0 --rounds 1000 --repeats 3 --output json-roundtrip-local.json
```

Adjust the CPU to the allowed local affinity set or omit
`--cpu`. `--skip-count` omits counted builds (as used in the pilot).
The script rejects a CLI whose debug Git identifier differs from
the product commit; it records hashes and writes progress after the
timed phase and then the final count phase (a `complete` flag).
Local timings and requested byte counts may differ; the ordinary
document outputs and the digest/count oracle must still match.
