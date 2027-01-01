# Independent std:os lookup comparison (Linux and macOS)

The optional reference uses Go's standard library `os.LookupEnv` in a separate
child process and compares it with actual Legacy Dev and Prod binaries compiled
from the same Legacy fixture used by the regular Rust integration test.
No Go installation is required to build or test Legacy normally.

Run from `legacy/` with the checkout's compiler and a local Go toolchain.

```sh
unset LEGACY_STDLIB
export LEGACY_CACHE="$PWD/target/os-study/cache"
cargo soft -- os_port:: --test-threads=2
target/debug/legacy test --stdlib=os
sh tests/references/os/check.sh
```

The shell script builds the four reference fixtures in Dev and Prod under
`target/os-study/check` and runs the Go comparators offline. On macOS, repeat
the filtered Cargo test with `TMPDIR="$(cd "$TMPDIR" && pwd -P)/"` to cover
the canonical temporary directory as well as the usual alias.

All lookup children receive an explicit environment containing only the
synthetic valid variable `A=prefix trap` and, where applicable, the synthetic
variable under test. The parent environment is never enumerated, changed
or forwarded by the comparison. The valid prefix detects accidental
lookup-name truncation at an equals sign or NUL.

## Lookup results on Linux and macOS

| Scenario | Go `os.LookupEnv` | Legacy `get_env` |
| --- | --- | --- |
| Missing | false, no value | `Ok(None)` |
| Empty, present | true, empty string | `Ok(Some(""))` |
| Present Unicode, spaces and '=' in value | true, same bytes | `Ok(Some(value))`, unchanged |
| Present bytes `dummy\xffvalue` (0xff invalid UTF-8) | true, original bytes, invalid UTF-8 | `Err(InvalidUnicode)`, no value in error |
| Invalid names "", "A=B", "A\0B", "=" | false, no value | typed `Err(InvalidName)` |

The external checker compares exact expected output of all three child
executables across missing, empty, Unicode, invalid UTF-8 and missing again.
The regular Rust test additionally covers the same API behavior on supported
platforms, with raw non-UTF-8 values checked only on Unix. This Go reference
does not claim byte-level equivalence on Windows.

## Read-only foundation comparison (Linux and macOS)

The separate `check-foundation.go` reference compares the snapshot, path
discovery, existing CLI arguments and target identity. It reuses Go's
`os.Environ`, `UserHomeDir`, `UserCacheDir`, `TempDir`, `Getwd`,
`Executable` and runtime constants in a synthetic child. The parent
does not enumerate, mutate or forward its actual environment. The
child omits raw undecodable bytes from JSON.

Five independent scenarios per profile cover a Unicode environment with
empty/equals/space values, missing cache configuration and fallback,
empty home/cache, relative configuration, invalid UTF-8 bytes.
Legacy rejects relative path values,
distinguishes invalid Unicode from absence and uses `x86_64`/`aarch64`
where Go uses `amd64`/`arm64`. Each executable's own path is checked.
Go's `darwin` corresponds to Legacy's `macos`. The checker compares file
identity across symlinks. No native Windows result is asserted.

## Expansion and local changes

`expand.go` uses Go's `os.Expand` with a synthetic map. Each of 100 combinations
of literals, missing variables, Unicode, empty values and non-recursive
replacements exercises all three missing-variable policies in each profile.
The Rust test covers the additional Legacy grammar, invalid Unicode, shadowing
and removal in a private list, estimated parallelism and target properties.
A second isolated test generates IDs in parallel and edits a real snapshot,
then reads the original variable again. `process_policy.go` continues to
check the pre-existing lexical validation fixture without starting a process
from Legacy.

For the optional allocation and timing comparison see
[the benchmark report](../../../../stdlib/os/BENCHMARK.md).

## Repeated reads from a sorted snapshot

Run `sh tests/references/os/reads.sh` from `legacy/` after the filtered tests.
Pass `--lock /path/to/shared.lock` to coordinate concurrent benchmarks.
On a busy lock the driver exits immediately. Only the optional comparator
uses Python, Go and the Unix file lock.

The Legacy binaries import the actual [example](../../../../examples/os_lookup/lookup.hl).
The Rust test uses a separate linear oracle for every supplied name, duplicates,
misses, Unicode and reversed input. The timing driver measures a batch with a
monotonic clock inside each process and validates the result against the Python
fixture. The dedicated counting executable reuses the allocation probe from
`text_diff`. It must report zero calls and bytes for lookups on an existing
list. The optional Go comparison shares the snapshot implementation with
`benchmark.sh`. The two drivers cover different inputs and time intervals.
