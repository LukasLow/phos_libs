# Signed duration arithmetic (local diagnostic)

Run from a checkout with the compiler built from the same source:
```sh
cd legacy
cargo build --locked
bash benchmarks/duration/run.sh "$PWD/target/debug/legacy" dev
bash benchmarks/duration/run.sh "$PWD/target/debug/legacy" prod
```
If Cargo uses a custom target path, pass the actual built compiler
instead. The script runs a tiny Legacy project with a clean per-profile
cache, identifies the actual duration/runtime rlibs, and links a Rust
harness with rustc opt-level=3. This measures the generated library
calls, not process startup, I/O, or the compiler. Each sample has
900,000 calls over nine signed values including zero, negative,
near-MIN/MAX and overflow. The reference is i64 checked_add and
wide i128 nearest with checked result. Output headerless CSV:
operation,repetitions,values,elapsed_ns,allocation_calls,digest.
Global allocator counts alloc/alloc_zeroed/realloc during the timed
loop; digest guards against dead-code removal and matched both paths.

Measured 27 Dec 2026 on Linux x86_64 cloud VM, AMD EPYC 9V74, nine
reported CPUs, Rust 1.101.0, compiler at owner main 42bb1d8 + current
duration branch with Stage 2 sources; no timing gate. Five sequential
samples per profile, median and range ns/call:

| Profile/implementation | Add median (min–max) | Nearest median (min–max) |
| --- | --- | --- |
| Dev Legacy rlib | 17.91 (16.30–18.44) | 31.75 (29.59–35.33) |
| Dev run Rust ref | 1.40 (1.38–1.60) | 8.90 (8.57–12.34) |
| Prod Legacy rlib | 5.57 (5.35–14.79) | 10.15 (8.55–12.66) |
| Prod run Rust ref | 1.51 (1.40–1.89) | 8.61 (8.35–13.34) |

All allocation counters were zero and all digests matched their
respective reference. Prod round timings overlap reference spread;
do not infer speed advantage. Checked add still slower than direct
checked_add, which compiler optimization may improve separately.
These are not a Go-throughput comparison or ARM measurements.
The separate Go arithmetic fixture provides numerical reference.

## Stage 3 text diagnostic

```sh
bash benchmarks/duration/run-text.sh "$PWD/target/debug/legacy" dev
bash benchmarks/duration/run-text.sh "$PWD/target/debug/legacy" prod
```

Same machine/compiler family as Stage 2, actual fresh profile rlibs,
with the additional core rlib linked for borrowed byte access.
Five samples, 300,000 calls each (six canonical strings including
zero, one ns, compound negative and MIN/MAX). Input strings are
constructed before timing. Exact parse and format expectations are
asserted before the measurement. Headerless CSV:
operation,repetitions,values,elapsed_ns,allocation_calls,allocation_bytes,digest.
The temporary interpolation baseline formatter is retained as
`text-interpolated.hl.txt` (not a module or public alternative); to
reproduce baseline, replace only `stdlib/time/duration/format_duration.hl`
in a disposable checkout, build with a fresh target and run the same
script. Repetitions and input corpus are identical.

| Profile/implementation | Parse median (min–max) ns | Format median (min–max) ns |
| --- | --- | --- |
| Dev interpolation baseline | 1209.01 (1001.49–1258.98) | 2177.80 (2120.63–2434.38) |
| Dev bounded ASCII buffer | 1801.17 (1506.09–1926.56) | 896.98 (762.42–945.50) |
| Prod interpolation baseline | 181.63 (160.31–184.57) | 343.90 (314.04–414.51) |
| Prod bounded ASCII buffer | 175.78 (157.16–214.17) | 153.22 (144.08–173.99) |

Both format variants produced the same digest, and the parser source
did not change; observed parse-time variation is local scheduling
noise, not a parser speed claim. In *every* sample the parser used
zero allocations, interpolation used 3,900,000 calls / 17,750,000
requested bytes, and the bounded buffer used 600,000 calls /
12,450,000 requested bytes (13 → 2 calls per format, 59.17 → 41.5
requested bytes/call). Output string creation is included; the
measurement is requested sizes, not resident memory.
The buffer handles all canonical I64 values and never grows in the
measured cases. Its two allocations reflect the fixed reserve and
final UTF-8 conversion. No third-party dependency or native formatter.
No cross-machine or general language performance inference.
