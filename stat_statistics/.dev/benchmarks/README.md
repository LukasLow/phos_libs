# Incremental statistics smoke measurement

Synthetic workload: one million values generated as index mod 97, no
stored observations, one read-only complete summary. This is an application
measurement using the existing bench CLI; compilation, reference and warmup
are excluded, process launch/capture, generation, Push and snapshot are
included. No separate allocation, per-call latency or throughput claim.

From the repo with the supported Rust toolchain:

```sh
cd legacy
cargo build --locked
root="$PWD"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
cp "$root/benchmarks/stats/online.hl" "$scratch/"
printf 'name = "stats_bench"\n' >"$scratch/legacy.toml"
for profile in dev prod; do
    (cd "$scratch" &&
        LEGACY_CACHE="$scratch/cache" "$root/target/debug/legacy" run online.hl -p "$profile")
    (cd "$scratch" &&
        LEGACY_CACHE="$scratch/cache" "$root/target/debug/legacy" bench online.hl -p "$profile" --samples 7 --warmup-ms 100 --json)
done
```

Actual measurement on 28 Dec 2026: exact source
`95501346d64e64044d1f3d265f8fc2b9754341e9` (the following benchmark
documentation commit only records the evidence), Debian 13 x86-64,
AMD EPYC 9V74, nine visible CPUs, Rust 1.101.0 / LLVM 23.1.8.
Raw reports included in this directory.

| Profile | Median ms | Min / max ms | Population stddev ms |
| --- | ---: | ---: | ---: |
| Dev | 59.691 | 50.618 / 80.087 | 8.837 |
| Prod | 45.678 | 27.717 / 54.209 | 8.193 |

All seven samples per profile passed CLI bytewise output verification.
Exact periodic integer counts give count 1,000,000, sum 47,999,055,
mean 47.999055, sample variance 784.0143281213032 and population
variance 784.013544106975. Observed variances 784.0143281212581
and 784.01354410693 in both profiles (relative error below 1e-12).
Cloud measurements were noisy with concurrent unrelated work; earlier
exploratory medians varied substantially. These are exploratory
observations, not a speedup, baseline comparison, allocation profile,
machine-independent threshold or stable-performance assertion.
