# JSON Alpha — reference decisions, 30 December 2026

This source comparison covers the language set in [CONTRIBUTING](../../CONTRIBUTING.md).
Links pin the files reviewed, including community projects considered separately.
“No codec” means no direct counterpart identified in that standard surface.
Only Go and Python were executed as independent references. No package here
is an implementation dependency or a performance result.

## Document, navigation and stream contracts

**Blood.** [anomalyco/blood 83bc9e6e5](https://github.com/anomalyco/blood/blob/83bc9e6e5749e99dc6963960ef3b4caa3329e8d6/std/json.blood) has the same `std/json.blood` blob
(`213af87a12f4e1b26239eb41908d6fa9a57d3a65`) as the
[review revision](https://github.com/anomalyco/blood/blob/8bc9a1acedb9ade3ede37b857578b8927f0abae8/std/json.blood).
Ordered Value retains duplicate fields. Its ordinary getter and DocNode
prefer the last match, Cursor prefers the first, and a derived struct can
reject a repeated known field. For `{"a":1,"\u0061":2}`, Legacy instead
rejects the second decoded name at parse time. A checked raw object also
rejects duplicates. A raw constructor alone gives no such guarantee.
Blood's borrowed Doc tape and Cursor/Pull avoid repeatedly building
subtrees. Legacy lends input to parse, owns the ordered result, traverses
borrowed paths and copies only requested text projections. Blood derives
typed codecs and can resolve byte offsets to one-based lines and byte
columns. The Alpha keeps nested token offsets and outer byte offsets.
No independent Blood community JSON codec was identified in the repository
search for `blood json anomalyco`. This is a search limitation.

The [Blood framer](https://github.com/anomalyco/blood/blob/83bc9e6e5749e99dc6963960ef3b4caa3329e8d6/std/json/framer.blood) checks container syntax, borrows a contiguous
value or buffers an in-flight value across chunks. Its [writer](https://github.com/anomalyco/blood/blob/83bc9e6e5749e99dc6963960ef3b4caa3329e8d6/std/json/writer.blood)
inserts punctuation and supports rollback. Legacy retains only the open
lexical token. A closing bracket can be a valid token on its own. The
caller owns every fragment and supplies punctuation. A failed write does
not advance the counters. Document validation belongs to `json:parse`.
JSON Lines is a physical, in-memory record cursor, with no stream I/O.

**Go baseline.** Go 1.27.4 [Decoder and Encoder](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/stream.go), [decoder rules](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/decode.go),
[scanner](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/scanner.go) and [encoder](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/encode.go) distinguish stream position, document
validation and typed decoding. `UseNumber` preserves number text in interfaces.
A second decode must see EOF for one document. `Token` validates nesting,
consumes commas/colons internally and reports an input position. Legacy
returns both punctuation tokens and half-open spans. Its number lookahead
may consume zero bytes while delivering a token. Go's ordinary decoder
replaces malformed Unicode in strings, and later duplicate members may
replace or merge earlier values. The reference checks UTF-8 separately
and tracks names per object. Go can reject unknown struct fields and
encode to a destination with a final LF. Legacy offers explicit LF records,
keeps exact lexemes and rejects invalid UTF-8 and unpaired surrogates.
For example, the integer `9007199254740993` survives without a Float step.
Escaping of HTML-sensitive characters and U+2028/U+2029 differs.

The separate [jsontext decoder](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/jsontext/decode.go) and [options](https://github.com/golang/go/blob/7b2881024c95a11ddb86663a616340aa3a88b67f/src/encoding/json/jsontext/options.go) under
`goexperiment.jsonv2` support structural skipping and choices for duplicate
names and invalid UTF-8. Functional checks used ordinary Go 1.27.5.
The [patch comparison](https://github.com/golang/go/compare/go1.27.4...go1.27.5)
includes changes to jsontext and v2. They are outside the measured v1
contract. Community [goccy/go-json 476d0bbcc](https://github.com/goccy/go-json/blob/476d0bbccc7a8dc020c0b48352559fcad55549ab/README.md) targets encoding/json compatibility. The standard
decoder remains the independent baseline, avoiding a second runtime dependency.

## Additional language and community comparisons

| Language | Standard or platform | Community | Decision for this Alpha |
|---|---|---|---|
| Rust | [rust-lang/rust b0e6c1421](https://github.com/rust-lang/rust/blob/b0e6c1421e0f4ff5f5ea58798c3e3448e2353e16/library/std/src/lib.rs) has UTF-8 and numeric primitives, no JSON codec. | [serde-rs/json fb0e0849a](https://github.com/serde-rs/json/blob/fb0e0849a5f39efdf2847519d762fd130ec9f290/src/value/mod.rs) uses a tree map by default with an optional order-preserving representation. | Keep an ordered member list and separate name checks. Sorting is explicit. |
| Elixir | [elixir-lang/elixir 6459f2504](https://github.com/elixir-lang/elixir/blob/6459f250435cf156156fbc09abf4bfcaa13dc8a5/lib/elixir/lib/json.ex) decodes to native terms and limits default integer conversion. | [michalmuskala/jason 4ede42858](https://github.com/michalmuskala/jason/blob/4ede42858eb19f80ec9e863aab52df466eab8608/lib/jason.ex) offers ordered objects and string reference/copy choices. | Bound lexeme bytes before conversion. Owned results release the source. |
| Python | [python/cpython ae7ed28ad](https://github.com/python/cpython/blob/ae7ed28ad9c65c2e971735b897da100411dd8feb/Lib/json/__init__.py) provides pairs and number hooks and optional non-finite handling. | [ijl/orjson bd00937c5](https://github.com/ijl/orjson/blob/bd00937c5c46ab20eb5d7fe1cfc034b906c4578f/README.md) emits bytes and enforces strict UTF-8. | Decode bytes strictly, preserve pairs and numeric text, reject constants in the oracle. |
| C | [bminor/glibc 04e750e75](https://github.com/bminor/glibc/blob/04e750e75b73957cf1c791535a3f4319534a52fc/stdlib/stdlib.h) provides conversion functions, no libc JSON DOM. | [ibireme/yyjson 2c91a2b50](https://github.com/ibireme/yyjson/blob/2c91a2b5061a0572d5fe8c36e7072aa401e0c9da/README.md) offers allocator selection and ordered, repeatable keys. | Reject duplicates and expose logical limits. Allocator behavior remains separate. |
| C++ | [cplusplus/draft 250b53ff8](https://github.com/cplusplus/draft/blob/250b53ff805d8dcce6873dcef244c402c1bdd85c/source/lib-intro.tex) has no standard JSON value interface. | [nlohmann/json e6074a630](https://github.com/nlohmann/json/blob/e6074a6306c77dae93d00bd6c4ec07d6aae54309/README.md) offers DOM and SAX-style parsing. | Keep a bounded tree and distinguish the lexical reader from structural events. |
| Zig | [ziglang/zig 18ce961fc](https://github.com/ziglang/zig/blob/18ce961fca33704095d3d09ddbc34703164812d0/lib/std/json.zig) separates slice scanning, dynamic values, typed decoding and a writer. | [getty-zig/json 4a38504ce](https://github.com/getty-zig/json/blob/4a38504cefdc9e5d64ae35364233d6fa4cb78edf/README.md) provides a serialization framework integration. | A borrowed chunk never escapes a call. Typed deserialization stays open. |
| Odin | [odin-lang/Odin 74db646d3](https://github.com/odin-lang/Odin/blob/74db646d3732928a0c15389a53e55ae153494d79/core/encoding/json/parser.odin) exposes allocator, specification and integer choices. | [z64/odin-pull-parser 94b37ca1a](https://github.com/z64/odin-pull-parser/blob/94b37ca1a6682d241ced6589c1d5f4632cb06720/README.md) checks expected tokens on demand. | Use one strict grammar with explicit token errors. No relaxed parser mode. |
| JavaScript | [tc39/ecma262 db75a09a0](https://github.com/tc39/ecma262/blob/db75a09a00ea648ad4e66657162e7b43f21922f8/spec.html) defines JSON.parse/stringify, Number conversion and revivers. | [josdejong/lossless-json c749e50d4](https://github.com/josdejong/lossless-json/blob/c749e50d48dca12f0d5bc5ee43dd27d834824903/README.md) preserves exact numeric formatting. | Preserve source spelling, including negative zero and exponent signs. |
| TypeScript | [microsoft/TypeScript c63de15a9](https://github.com/microsoft/TypeScript/blob/c63de15a992d37f0d6cec03ac7631872838602cb/src/lib/es5.d.ts) declares JSON.parse returning any, using the JS runtime. | [gcanti/io-ts 864a3a2f0](https://github.com/gcanti/io-ts/blob/864a3a2f03c5d7b974afeb1da0faf46c21758779/README.md) separates runtime decoders and schemas. | A successful parse makes no schema or typed-record claim. |
| Node.js | [nodejs/node 5e24b8d0a](https://github.com/nodejs/node/blob/5e24b8d0a6a93948739678df1acdb27ea04625ee/doc/api/readline.md) supports line events and CRLF options, with JS JSON semantics. | [uhop/stream-json 448386961](https://github.com/uhop/stream-json/blob/448386961a99a29cce9aa15ab35c524ecce3c2f8/README.md) supplies a token pipeline and filters. | Keep physical byte offsets and record budgets, excluding transport and backpressure. |
| Julia | [JuliaLang/julia 6a3078eb3](https://github.com/JuliaLang/julia/blob/6a3078eb31030846f0fac6c7fbdcecbb0a9f737d/stdlib/Makefile) covers standard modules, no dedicated JSON codec identified. | [JuliaIO/JSON.jl c765e50ae](https://github.com/JuliaIO/JSON.jl/blob/c765e50ae1e04923354a4aaf4d6272d110436a6c/README.md) supports dynamic and custom result types. | Preserve raw values with checked projections. |
| Nim | [nim-lang/Nim 79b1dcbf0](https://github.com/nim-lang/Nim/blob/79b1dcbf0cb21991cbf950c68dfb10da9d609054/lib/pure/json.nim) offers JsonNode and parsing into a tree. | [treeform/jsony ce1ea8445](https://github.com/treeform/jsony/blob/ce1ea84458c721947bd8e86ec065eeefab2656f1/README.md) supports direct object mapping and hooks. | Unknown-field handling needs a separate decode contract. |
| Haskell | [haskell/haskell-report f6a7d7328](https://github.com/haskell/haskell-report/blob/f6a7d7328cd9c1452899f7727aa884ff5b1bf8f2/README) defines the report scope, no built-in JSON codec. | [haskell/aeson 9e12d0e56](https://github.com/haskell/aeson/blob/9e12d0e56b467a907fad6d31a10d6f342df6a362/src/Data/Aeson.hs) exposes typed conversions and eitherDecode errors. | Preserve typed failure causes through each layer. |
| C# | [dotnet/runtime 22ab30648](https://github.com/dotnet/runtime/blob/22ab306486030d5520156f202fe3da76de7d3c17/src/libraries/System.Text.Json/src/System/Text/Json/Reader/Utf8JsonReader.cs) supports forward-only UTF-8 reading with reader state and consumed bytes. | [JamesNK/Newtonsoft.Json aa5337a19](https://github.com/JamesNK/Newtonsoft.Json/blob/aa5337a19beb99e513d36c7a8c0b17fff4f4ad26/Src/Newtonsoft.Json/JsonReader.cs) supplies a stateful token reader with path information. | Keep explicit consumed bytes and consuming EOF. Full paths remain open. |
| F# | [dotnet/fsharp 12f9a999a](https://github.com/dotnet/fsharp/blob/12f9a999aa70e954d4f26ed2f6f6e5decd0db65c/src/FSharp.Core/FSharp.Core.fsproj) shares the .NET runtime above, no independent FSharp.Core JSON codec. | [thoth-org/Thoth.Json 1c6fe7584](https://github.com/thoth-org/Thoth.Json/blob/1c6fe75848d4c6f35441d36582c0ac22a33ab736/README.md) separates encoders and decoders. | Defer user-defined codecs and retain checked path access. |
| OCaml | [ocaml/ocaml d2b1ec366](https://github.com/ocaml/ocaml/blob/d2b1ec366f6ac85117d5eab76b77b27200fa67ec/stdlib/stdlib.mli) has no built-in JSON tree. | [ocaml-community/yojson df9e87cde](https://github.com/ocaml-community/yojson/blob/df9e87cdef7c0fcddf7fa7d4e8e6d8a45c95bcab/README.md) provides nested trees including Safe and supports JSON5 separately. | Accept strict JSON only and keep exact number text. |
| Gleam | [gleam-lang/stdlib 38bd7a182](https://github.com/gleam-lang/stdlib/blob/38bd7a182af93976a206361a4bb752e9fa7e9427/README.md) separates the standard library from JSON support. | The separately maintained first-party [gleam-lang/json 9792d8a5e](https://github.com/gleam-lang/json/blob/9792d8a5ec14e03760f8ccbc8992dff4d45105fe/src/gleam/json.gleam) uses dynamic decoders and structured errors. No third-party equivalent verified. | Keep parse errors distinct from projection failures. |

## Translation to tests and costs

The [integration tests](../../legacy/tests/json-port.rs) check both profiles.
They cover Unicode, exact numbers, duplicate decoded keys, physical writer
indices under sorting, borrowed input reuse, every split of malformed
tokens, repeatable JSONL errors and terminal reader failures. The
[capability catalogue](../../stdlib/.index/todo/format/json.toml) additionally
proposes line/column diagnostics, structural tokens, destination encoding,
typed decoding, tree-free validation, file validation and schema inspection.
These and complete writer ancestor paths remain follow-ups.

For n input bytes the reader's framing and final token checks take O(n)
time, with O(longest token) pending storage plus the returned value. The
fragment writer may move a token once to prepend a space. The sequence
writer appends directly with amortized linear growth. Document parsing
adds ordered-map comparisons per object and stores the owned tree.
Writing follows each bounded path from the root and optionally sorts keys.
Go's generic maps, runtime GC and token grammar have different costs.
Allocation counts, retained capacity and RSS answer different questions.
