#!/usr/bin/env bash
set -euo pipefail
export PHOS="${1:-${PHOS:-phos}}"
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
python3 -B "$here/../../../.dev/probe.py" -p "${2:-prod}" --output "$work/bench" "$here/arithmetic.rs"
for _ in 1 2 3 4 5; do "$work/bench"; done
