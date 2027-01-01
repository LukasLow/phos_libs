#!/usr/bin/env bash
# From legacy/, after cargo soft -- time_port::
set -euo pipefail
export GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0
work=$(mktemp -d "$PWD/target/time-bench.XXXXXX")
trap 'rm -rf "$work"' EXIT
baseline=${TIME_BASELINE:-63d88e895a25acbdf33af96ae72a0600f640a28a}
base_commit=$(git rev-parse --verify --end-of-options "$baseline^{commit}")
(cd .. && git archive "$base_commit" -- stdlib) | tar xf - -C "$work"
echo 'name = "timeprobe"' > "$work/legacy.toml"
for version in baseline current; do
    export LEGACY_CACHE="$work/$version"
    export LEGACY_STDLIB="$work/stdlib"
    flags=()
    packages="time time:datetime"
    if [[ $version == current ]]; then
        export LEGACY_STDLIB="$PWD/../stdlib"
        flags+=(--cfg current)
        packages+=" time:zone"
    fi
    printf 'import %s\n\ndef main():\n    print(time:monotonic(), datetime:from_epoch(0, 0))\n' "$packages" > "$work/main.hl"
    target/debug/legacy build "$work/main.hl" -p prod
    std="$LEGACY_CACHE/std"
    for dir in "$std/runtime" "$std"/pkgs/*; do flags+=(-L "dependency=$dir"); done
    clock=("$std"/pkgs/time/lib*.rlib)
    dt=("$std"/pkgs/time__datetime/lib*.rlib)
    flags+=(--extern "clock=${clock[0]}" --extern "dt=${dt[0]}")
    if [[ $version == current ]]; then
        zone=("$std"/pkgs/time__zone/lib*.rlib)
        flags+=(--extern "zone=${zone[0]}")
    fi
    for mode in time memory; do
        rustc --edition 2024 -O --cfg "$mode" "${flags[@]}" benchmarks/time/probe.rs -o "$work/$version-$mode"
    done
done
GOPROXY=off GOTOOLCHAIN=local go build -o "$work/go" benchmarks/time/probe.go
TZ=UTC GOMAXPROCS=1 python3 benchmarks/time/measure.py "$work"
if [[ -n ${ZONE_REFERENCE:-} ]]; then
    rustc --edition 2024 -O "${flags[@]}" tests/references/datetime/zone_audit.rs -o "$work/audit"
    python3 tests/references/datetime/zone_reference.py "$ZONE_REFERENCE" | "$work/audit"
fi
