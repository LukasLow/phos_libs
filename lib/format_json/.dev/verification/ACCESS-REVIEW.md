# Stage 3 — bounded typed JSON path access (2026-12-28)

The existing string codec, number grammar, parser and bounded writer retain
their APIs. No new dependency or compiler change. A free Legacy function
cannot return a borrowed nested JsonValue, so no subtree clone or fake
view is exposed. The bounded native navigation walk lends root and path
only for the call; it does not allocate a path, clone keys or recursively
visit other subtrees. Accessors project a kind, boolean, container length,
or a selected owned scalar string/number lexeme. Number conversions reuse
existing checked lexical integer and finite binary64 APIs, not implicit
numeric coercion. Their selected lexeme copy is bounded before allocation.

Path steps are literal decoded keys and zero-based signed array indices.
Key matching is byte-exact UTF-8, no normalization or JSON Pointer
syntax. Missing, null, wrong kind, out of bounds and duplicate requested
key are distinct. At an object step, the requested key and each compared
member name consume one shared byte budget; member visits consume a
shared count budget. After a match the scan continues so a second
matching member cannot silently win. Limits are checked before comparison
or projection; zero and exact boundaries are meaningful. A path has at
most 128 steps; large raw trees remain owned by their caller.
Unrelated raw duplicates, invalid lexemes in unvisited subtrees and
structural kind/length queries do not imply validation of the whole
tree. Selecting a number validates its lexeme; stringify validates all
encountered members and lexical values.

Typed error step is the index of the failing path segment or the
path length for the selected value; numeric error retains its inner
typed cause. Budget precedence is first detected error and no partial
successful result. Only selected strings/lexemes allocate an output
string, with fallible reservation after the selected UTF-8 byte limit.
No process-memory, exact allocator-capacity or general OOM claim.

Native Rust integration regressions compare real Dev/Prod access across
nested object/array paths, null, false/true, exact beyond-binary64
integers, exponent spelling and conversion errors, literal slash/tilde
and distinct normalized/combining names, raw duplicate/error cases,
wrong kinds, negative/OOB indices, exact and one-short cumulative work
limits, selected byte limits and path hard maximum 128 vs 129.
Stringify after repeated access confirms the original tree is unchanged.

Optional independent reference:
`python3 verification/json/compare_access.py legacy/target/debug/legacy`.
Python stdlib decoder retains Number via parse_int/parse_float hooks;
Go json.Decoder.UseNumber separately checks each path's exact projection.
For 157 paths/300 projection results per profile in valid shared
documents both independently compare kind, boolean, string, lexeme,
or physical container length; Legacy actual Dev/Prod checks the same.
Go/Python ordinary JSON implementations may accept duplicate names,
nonfinite or unpaired surrogate text, unlike this strict parser; those
are not used as the rejection oracle. Existing parser/writer/reference
corpora remain unchanged.

This is not JSON Pointer, JSONPath query grammar, typed-struct
serialization, complete Writer error paths, incremental token/JSONL
access, or a full-tree validation boundary for arbitrary raw objects.
