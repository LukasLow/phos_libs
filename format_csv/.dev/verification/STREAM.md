# CSV review and reproducible checks, 2026-12-29

The [handbook](../../legacy/static/docs/csv.md) defines the alpha API.
This updates the earlier [reader review](../../stdlib/csv/REVIEW-READER.md)
and [writer probe](WRITER-BENCHMARK.md). The path remains `csv`.
The [format catalogue](../../stdlib/.index/todo/format/csv.toml) describes
capabilities. Existing names stay usable.

| Catalogue | Export and coverage |
| --- | --- |
| Dialect | CsvDialect, CsvReadOptions and CsvWriteOptions. Distinct scalar delimiter and quote, doubled quote, LF/CRLF, explicit comment marker or zero. |
| read | next_record/read_all, next_into and read_stream. Strict syntax, five budgets, optional width, absolute field starts, double-buffered publication. |
| read_header | read_header, header_from_record, header_index and next_header_record. Exact distinct names, header width. Use header_from_record on a copy of the first streamed row. |
| read_delimited | read_delimited with optional header, explicit schema and comments. convert_row works independently on a published row. |
| write | write_record, write_into and write_stream. Exact preflight, complete row before first write, cumulative bytes and rows for streams. |
| write_delimited | write_all with a positive expected_columns and an explicit dialect and terminator. Variable width remains opt-in via -1. |

## Ownership and limits

Both input paths drive the same Legacy transitions, with no reparsing of
a partial row. The scanner records pending CR and closing quote, recognizes
a comment only at record start and treats LF in quoted data as a physical
line break. Short reads retain at most three bytes of an unfinished scalar
across a refill. A fixed 4096-byte buffer stores read-ahead. Stream
consumption stops at the limit plus a possible single EOF probe. Earlier
complete rows can be returned before a bad suffix is examined.

Record syntax, numeric budgets, positions, ownership changes, short
transfer loops and schema selection are in Legacy. Safe Rust std bridges
supply UTF-8 scalar access, string search/slice append, capacity management,
buffer moves and the existing runtime parsers for i64, f64 and bool. This
avoids a second number grammar, raw pointers and a Unicode-scalar input
list. No compiler change or new provider. The only io imports are
`ReadOutcome` and `IoErr`, both present on main at 518faba. The inferred
write method returns Result[Int, IoErr]. It requires no API from #131.

Parsing and writing are linear in bytes plus fields. Exact header duplicate
checks are pairwise, with string comparison costs. Buffered input retains
two lists of owned strings and positions. Each string may retain its own
high-water capacity. Varying widths can discard columns or grow them again.
These logical limits do not bound allocator metadata, total retained
capacity or time spent waiting on an external source. A writer stages one
encoded row and moves its allocation through a byte list. Only complete
rows advance the record count. Confirmed writes count even on later error.
The sink owns flushing and closing. Use a new stream after terminal errors.
The text APIs retain their retry semantics.

## Reproduction from legacy/

Use the checkout's compiler and replace the executable path for a private
Cargo target. The optional comparisons require Python and Go only here.

```sh
cargo soft -- csv_
compiler="$PWD/target/debug/legacy"
"$compiler" std csv --tree
"$compiler" test --stdlib=csv
python3 ../verification/csv/multi-reference.py --compiler "$compiler"
python3 ../verification/csv/writer-reference.py --compiler "$compiler"
python3 ../verification/csv/stream-reference.py --compiler "$compiler"
sh ../verification/csv/stream-benchmark.sh "$compiler"
```

The two [integration](../../legacy/tests/csv-port.rs)
[suites](../../legacy/tests/csv-stream.rs) exercise 13 tests in Dev and
Prod. They cover delayed I/O errors, zero and impossible counts, truncated
and invalid UTF-8, cuts at the actual buffer boundary, strict quotes,
CRLF, comments, shape, header and conversion errors, retry and unchanged
last output, limits and byte-exact partial write progress. The inline CSV
test also passes. The planner reports alpha and ready.

The separate Python 3.15.3 and Go 1.27.5 runs checked 11 multi-record
cases (159 rows, eight shared Go cases), 36 exact writer cases (12 shared
Go cases) and six executable handbook examples per profile. For four
additional tables Python generated independent wire bytes with LF or
CRLF and two dialects. At every first chunk size from 1 through input
length, Legacy read the expected cells and wrote back identical bytes.
Python decoded across all 298 splits. Go decoded across 122 compatible
splits with embedded CRLF normalized to LF. The other dialect uses a
multibyte quote. The manual cases separately check optional comments,
malformed data and Legacy-specific blank rows. No external oracle is part
of the normal build or test suite.

## Time and allocation measurements

Apple M1 Max, macOS 27.3.1 arm64, rustc 1.100.1, LLVM 23.1.7, Legacy
0.0.2. The script links actual Dev and Prod rlibs in separate caches,
using opt-level 0 and 3 for the respective Rust probes. The same compiler
builds the baseline standard library from Git commit
`6722714c8603748865f8212073b7c7b05c75a2e0`. Go uses its standard build
and GOMAXPROCS=1. The input has four fields, including a quoted field
containing é, an emoji, a comma, a quote, a letter and LF. There are zero
rows, 256 short rows or one row with the quoted payload repeated 8192
times. The tests verify each output inside the timed work. Conversion
starts with decoded fields and builds owned text, integer and boolean
values. Three warmups precede nine samples of 1000, 10 or 2 invocations
respectively. [Full results](stream-results.txt) give minimum, median and
maximum nanoseconds per input, plus allocation counts and sizes.

| Median µs per input | 7168 B Dev | Prod | Go | 90129 B Dev | Prod | Go |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| read_all | 693.3 | 128.7 | 38.6 | 4896.8 | 897.9 | 303.7 |
| write_all | 777.1 | 43.6 | 24.6 | 2246.1 | 359.2 | 348.0 |
| next_into | 628.4 | 97.1 | — | 4819.2 | 873.6 | — |
| read_stream including construction | 639.2 | 116.0 | 31.5 | 5656.0 | 1055.8 | 281.3 |
| read_stream reusing storage | 624.0 | 113.5 | — | 5620.6 | 1048.4 | — |
| write_stream | 752.4 | 53.0 | 23.7 | 2236.1 | 357.7 | 333.7 |
| convert_row | 121.3 | 18.5 | 19.9 | 4.6 | 4.3 | 4.0 |

For 256 rows, Prod stream read spanned 113.0–116.1 µs after warmup and
write 51.8–58.6 µs. Go reader creation is included since encoding/csv
has no reset method. Both stream writers reuse a memory sink. Go buffers
writes and flushes once per input. The Legacy sink confirms each row.
Go and Legacy expose different position, validation and resource contracts.

Prod read_all went from 122.0 to 128.7 µs and 826.9 to 897.9 µs. Both
ranges overlap the baseline. The new reader tracks all field starts,
maintains two row buffers, checks comment state and resolves quote pairs
across calls. This adds work even on an in-memory string. Two extra
position lists cost 384 peak bytes on the 256-row case. Prod write_all
went from 53.0 to 43.6 µs and 742.1 to 359.2 µs by searching for quotes
and appending spans. Go still reads faster on both nonempty inputs.
The Dev baseline for short writes and several Go samples had substantial
spread. No throughput threshold or general speedup is inferred.

Allocation diagnostics run separately from the timing loops. Legacy
uses the original probe's System allocator counters, including requested
reallocation sizes and peak live requested bytes. Go uses the difference
of runtime.MemStats Mallocs and TotalAlloc averaged over a batch. Those
bytes include Go size classes. Neither is RSS. The cold Legacy reader
requested 4768 bytes (13 allocations and 2 reallocations, peak 4752)
and 266544 bytes (7 and 14, peak 135480) respectively. Go ReuseRecord
used 270 allocations / 10832 bytes and 35 / 478480. For the fixed
shapes, warmed next_into, read_stream and write_stream made zero further
allocations in both profiles. The sink and previously retained capacity
are excluded from those warm counts. Conversion allocated three times
per row, including the two owned strings. Collecting all records still
allocates their contents. An empty input does no row work.

## Reference decisions

Reviewed on 2026-12-29. Only the Go and Python comparisons above are
executable cross-language checks. The other sources inform the API.

- [RFC 4180 §2](https://www.rfc-editor.org/rfc/rfc4180.html#section-2)
  supplies the CRLF, doubled quote, optional final terminator and header
  cases. LF, alternate scalars and comments are explicit extensions.
- [Blood pkg/csv 146b022](https://github.com/anomalyco/blood/blob/146b02232837a460316dee91106609de7cb5a350/pkg/csv/README.md)
  is a package alongside the standard modules. Its successful replacement
  of an owned record and comment recognition at record start match the
  chosen rules. Legacy validates UTF-8 and stores owned strings. Byte
  projections, unvalidated spans and SIMD masks are outside this API.
- [Go encoding/csv](https://pkg.go.dev/encoding/csv) skips blank lines,
  normalizes CRLF and offers ReuseRecord. Legacy preserves blank rows as
  one empty field and preserves quoted CRLF. [GoCSV f376f13](https://github.com/gocarina/gocsv/tree/f376f13244814d6d8764ea2b6cc7bc5a99855252)
  maps structs. Explicit columns avoid reflection.
- [Python csv](https://docs.python.org/3/library/csv.html) accepts dialects
  and strict reading, with [] for a blank line. [pandas 3.1.2](https://pandas.pydata.org/docs/reference/api/pandas.read_csv.html)
  supports many inferred conversions. Here only the requested types are
  converted, with no implicit missing values or trimming.
- [Rust std::io](https://doc.rust-lang.org/std/io/trait.Read.html) and
  [libc getline](https://man7.org/linux/man-pages/man3/getline.3.html)
  supply byte or physical line operations. A quoted record may span lines.
  [Rust csv 1.4](https://docs.rs/csv/1.4.0/csv/struct.ReaderBuilder.html)
  exposes dialect and flexibility options. [libcsv b1d5212](https://github.com/rgamble/libcsv/tree/b1d5212831842ee5869d99bc208a21837e4037d5)
  parses chunks with callbacks. The Legacy caller pulls one complete row.
- [Elixir NimbleCSV 1.3.1](https://hexdocs.pm/nimble_csv/NimbleCSV.html)
  supports streams and binary references. Owned output avoids retaining
  the input. [Odin core 39feafa](https://github.com/odin-lang/Odin/tree/39feafa5f56b3b1e687b747eecf03ee82a72b631/core/encoding/csv)
  provides a CSV reader. The [Odin example fcb8c6d](https://github.com/Gerardo02/csv-parser/blob/fcb8c6dd72a735bcc2a1f4f5ebb5944876720f3d/main.odin)
  is an application, with no extra runtime required here.

Additional catalogue comparisons, with community options kept separate
from the core API, follow below. No library listed here is linked.

| Ecosystem | Reference and decision |
| --- | --- |
| C++ and Zig | [fast-cpp-csv-parser 574a9fe](https://github.com/ben-strasser/fast-cpp-csv-parser/tree/574a9fe4d323ba63416877a4a5fe59088d37aa34) and [zig_csv 06b1864](https://github.com/matthewtolman/zig_csv/tree/06b18644ef293b9b2def9885a9b460026fc420c4) offer configurable parsing. Legacy uses runtime options and two owned rows without a required template or allocator argument. |
| JavaScript, TypeScript, Node | [csv-parse comment rules](https://csv.js.org/parse/options/comment/) and [node-csv 6d2be8c](https://github.com/adaltas/node-csv/tree/6d2be8c92db32af397aaad0303c0b0f9ed803ed1) cover inline markers too. Only record-start comments are recognized here. |
| Julia | [DelimitedFiles 9614b48](https://github.com/JuliaData/DelimitedFiles.jl/tree/9614b48b2450e766cc25cc20dc14c51276d3a373) and [CSV.jl 1e5fe9f](https://github.com/JuliaData/CSV.jl/tree/1e5fe9f23c56ecb3160c90fd7d14816b311745c5) motivate explicit separator, shape and field conversion controls. |
| Nim | [std/parsecsv](https://nim-lang.org/docs/parsecsv.html) and [csvtools 7cba565](https://github.com/andreaferretti/csvtools/tree/7cba565adb4efffda1837ff2c5a1769c5abf5531) cover rows and typed iteration. There is no date or locale inference here. |
| Haskell, OCaml and Gleam | [cassava 4deed6e](https://github.com/haskell-hvr/cassava/tree/4deed6e10bb7f6d3d035abf1aeaed9ff547f700b), [opam csv](https://opam.ocaml.org/packages/csv/) and [gsv 7fabcec](https://github.com/giacomocavalieri/gsv/tree/7fabcec09acfeecb2c88aae84f14e71be083cf84) offer dedicated CSV packages. Legacy separates table collection, iteration and typed conversion. |
| C# and F# | [CsvHelper 85f60c5](https://github.com/JoshClose/CsvHelper/tree/85f60c5ea6c117c9473788aeb79217231921a717) and [FSharp.Data 639c9c3](https://github.com/fsprojects/FSharp.Data/tree/639c9c37cb80b9a94b2957b110fa6c3607dde7ce) offer typed APIs. Legacy returns CsvValue variants and a field position on conversion failure. |
