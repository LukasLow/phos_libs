#!/bin/sh
# From legacy/ with wasm32-unknown-unknown, wasm-ld and Node installed.
set -eu
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export LEGACY_STDLIB="$PWD/../stdlib"
target=wasm32-unknown-unknown
for profile in dev prod; do
    export LEGACY_CACHE="$work/$profile"
    "$1" build benchmarks/map/main.hl -p "$profile"
    opt=0
    if [ "$profile" = prod ]; then opt=3; fi
    compile() {
        rustc --target "$target" --edition=2024 -C opt-level="$opt" "$@"
    }
    compile --crate-type rlib --crate-name legacy_runtime \
        "$LEGACY_CACHE"/std/runtime/legacy_runtime-*.rs -o "$work/liblegacy_runtime.rlib"
    compile --crate-type rlib --crate-name map \
        --extern legacy_runtime="$work/liblegacy_runtime.rlib" \
        "$LEGACY_CACHE"/std/pkgs/map/legacy_std_map-*.rs -o "$work/libmap.rlib"
    compile --crate-type cdylib --extern map="$work/libmap.rlib" -L "$work" \
        -C linker=wasm-ld -C link-arg=--max-memory=33554432 \
        tests/references/map_reserve.rs -o "$work/test.wasm"
    node - "$work/test.wasm" <<'JS'
const binary = require("node:fs").readFileSync(process.argv[2]);
const { check } = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
for (const [index, label] of ["absolute", "additional", "buckets"].entries()) {
    const status = check(index);
    console.log(label, status);
    if (status !== 0) process.exitCode = 1;
}
JS
done
