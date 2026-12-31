#!/usr/bin/env bash
# Usage: bash run-paired.sh /absolute/compiler {dev|prod} /absolute/prior/stdlib /absolute/new/stdlib
# Compile identical harnesses once, then alternate which version goes first.
set -euo pipefail
compiler="$(realpath "$1")"; profile="$2"; baseline="$(realpath "$3")"; candidate="$(realpath "$4")"
case "$profile" in dev|prod) ;; *) echo "invalid profile" >&2; exit 2 ;; esac
source_file="${LEGACY_BENCH_SOURCE:-$(dirname "$(realpath "$0")")/detailed.rs}"
source_file="$(realpath "$source_file")"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
for variant in baseline candidate; do
  dir="$work/$variant"; mkdir "$dir"
  if [[ "$variant" == baseline ]]; then export LEGACY_STDLIB="$baseline"; else export LEGACY_STDLIB="$candidate"; fi
  export LEGACY_CACHE="$dir/cache"
  printf 'name = "net_probe"\n' >"$dir/legacy.toml"
  printf 'import net\ndef main():\n    print(net:parse_ip("::1"))\n' >"$dir/main.hl"
  "$compiler" run "$dir/main.hl" -p "$profile" >/dev/null
  rlib=("$LEGACY_CACHE"/std/pkgs/net/lib*.rlib); runtime=("$LEGACY_CACHE"/std/runtime/lib*.rlib)
  test ${#rlib[@]} -eq 1; test ${#runtime[@]} -eq 1
  flags=()
  # R5 introduced append. Later comparisons can use it in both builds.
  if [[ "${LEGACY_BENCH_APPEND:-0}" == both || ( "$variant" == candidate && "${LEGACY_BENCH_APPEND:-0}" == 1 ) ]]; then
    flags=(--cfg net_append)
  fi
  rustc ${flags[@]+"${flags[@]}"} --edition 2024 -C opt-level=3 --extern "legacy_std_net=${rlib[0]}" -L "dependency=$(dirname "${runtime[0]}")" -L "dependency=$LEGACY_CACHE/std/pkgs/core" "$source_file" -o "$dir/bench"
done
# Optionally run Go between the two libraries in each pair. The Go process
# has its own output because its available operations differ from Rust.
if [[ -n "${LEGACY_BENCH_GO:-}" ]]; then
  : "${LEGACY_BENCH_GO_CSV:?set output path for Go samples}"
  : > "$LEGACY_BENCH_GO_CSV"
fi
for sample in 1 2 3 4 5; do
  if (( sample % 2 )); then order=(baseline candidate); else order=(candidate baseline); fi
  for variant in "${order[@]}"; do
    "$work/$variant/bench" | sed "s/^/$sample,$variant,/"
    if [[ -n "${LEGACY_BENCH_GO:-}" && "$variant" == "${order[0]}" ]]; then
      "$LEGACY_BENCH_GO" | sed "s/^/$sample,/" >> "$LEGACY_BENCH_GO_CSV"
    fi
  done
done
