#!/bin/sh
# Run from legacy/. Both comparisons use commits already present locally.
set -eu
compiler=${1:-"$PWD/target/debug/legacy"}
here="$PWD/../verification/csv"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
printf 'name = "csv_probe"\n' > "$work/legacy.toml"
printf 'import csv\ndef main():\n    print(csv:csv_reader())\n' > "$work/main.hl"
case ${2-} in
    '') reference=baseline; revision=6722714c8603748865f8212073b7c7b05c75a2e0 ;;
    --stream) reference=previous; revision=e1605f3e000adeffac30aecde0ac9d31279cc356 ;;
    *) echo "usage: $0 [compiler [--stream]]" >&2; exit 2 ;;
esac
GIT_NO_LAZY_FETCH=1 git -C .. archive -o "$work/reference.tar" "$revision" stdlib
tar -xf "$work/reference.tar" -C "$work"
for version in "$reference" current; do
    export LEGACY_STDLIB="$PWD/../stdlib"
    if [ "$version" = "$reference" ]; then export LEGACY_STDLIB="$work/stdlib"; fi
    for profile in dev prod; do
        echo "$version $profile"
        export LEGACY_CACHE="$work/$version-$profile"
        "$compiler" run "$work/main.hl" -p "$profile" >/dev/null
        cache="$LEGACY_CACHE/std"
        lib=$(find "$cache/pkgs/csv" -name '*.rlib')
        opt=0
        if [ "$profile" = prod ]; then opt=3; fi
        rustc --edition=2024 -C opt-level="$opt" --cfg "$version" "$here/stream-benchmark.rs" \
            --extern "legacy_std_csv=$lib" -L "dependency=$cache/runtime" \
            -L "dependency=$cache/pkgs/io" -o "$work/probe"
        "$work/probe"
    done
done
echo Go
GOMAXPROCS=1 go run "$here/stream-benchmark.go"
