#!/usr/bin/env bash
set -euo pipefail
dir="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export GOTOOLCHAIN=local GOPROXY=off GOMAXPROCS=1
for mode in time_only memory; do
    python3 -B "$dir/../../../.dev/probe.py" --cfg "$mode" --output "$work/$mode" "$dir/probe.rs"
done
go build -o "$work/go" "$dir/probe.go"
python3 -B "$dir/measure.py" "$work" "$@"
