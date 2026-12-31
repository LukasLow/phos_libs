# CSV writer allocation and runtime smoke measurement

Exact measured functional source `bf562ae1c8315a37f76a97a0383efc428878b45d`,
on 28 Dec 2026. This follow-up adds the reproducer/report only. Debian 13
x86-64, virtual AMD EPYC 9V74, Rust 1.101.0 / LLVM 23.1.8. No third-party
crates. The probe links the actual generated Legacy CSV Rlib in each
profile; the small Rust harness itself uses the standard debug profile.

From repository root with the documented pinned compiler toolchain:

```sh
cd legacy
cargo build --locked
root="$PWD"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
printf 'name = "csv_writer_probe"\n' >"$scratch/legacy.toml"
cat >"$scratch/main.hl" <<'HL'
import csv
def main():
    print(csv:write_all([], csv:CsvWriteOptions(csv:csv_dialect(), csv:CsvLimits(10,10,1,10,1), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, -1)))
HL
for profile in dev prod; do
    cache="$scratch/cache-$profile"
    (cd "$scratch" &&
        LEGACY_CACHE="$cache" "$root/target/debug/legacy" run main.hl -p "$profile")
    lib="$(find "$cache/std/pkgs/csv" -name '*.rlib' -type f)"
    rustc --edition=2024 "$root/../verification/csv/writer-benchmark.rs" \
        --extern "lib=$lib" -L "dependency=$cache/std/runtime" \
        -L "dependency=$cache/std/pkgs/text" -L "dependency=$cache/std/pkgs/core" \
        -o "$scratch/probe"
    "$scratch/probe"
done
```

Input: one 1,048,576-byte UTF-8 field formed by repeating
ä, emoji, Chinese scalar, e with combining mark, comma, quote, CRLF
65,536 times. One row, Minimal quoting, CRLF terminator, expected
output 1,114,116 bytes. Input, options, independent expected string and
budget-rejection options constructed outside the allocation counter.
Success exactly equal to the independent String-replacement reference.
A total-budget one byte below the exact output must fail before
reservation. Allocation counters active for isolated samples only.
Three warmups, seven single-call timings including output equality
check and destruction, no timing threshold.

| Profile | Success allocations / reallocations | Rejected allocations / reallocations | Median ms | Min / max ms |
| --- | ---: | ---: | ---: | ---: |
| Dev | 1 / 0 | 0 / 0 | 125.908 | 94.699 / 129.162 |
| Prod | 1 / 0 | 0 / 0 | 11.077 | 10.834 / 11.306 |

Raw ns in measured order:

- Dev: 128073325, 125136092, 125907662, 129161590, 94698780, 126243064, 125334322.
- Prod: 11077420, 11272135, 11305884, 11248580, 11034937, 10834494, 11040936.

Observed on exact generated Rlibs, independently confirmed profile
selection using fresh profile-specific caches. Cloud contention
was not eliminated. No previous Writer implementation exists as a
baseline; these are neither a speedup nor a general allocator contract,
process-memory measurement, or statistical performance guarantee.
