#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export PHOS_HOME="$work/home"
go build -o "$work/reference" "$here/bench.go"
for profile in dev prod; do
    "${PHOS:-phos}" run "$here/oracle.phos" -p "$profile" > "$work/result"
    diff -u "$here/oracle.txt" "$work/result"
    python3 -B "$here/../../../../../.dev/probe.py" -p "$profile" --cfg count_allocs "$here/bench.rs"
done
python3 -B "$here/../../../../../.dev/probe.py" "$here/bench.rs"
GOMAXPROCS=1 "$work/reference"
