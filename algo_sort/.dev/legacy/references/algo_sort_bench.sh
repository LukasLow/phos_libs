#!/bin/sh
# From legacy/, with a freshly built checkout compiler.
set -eu
compiler=${1:-target/debug/legacy}
suite=${2:-all}
case "$suite" in
    all) baseline=5fd6e1a958dfa354db4dc3cf11283736881e76ce ;;
    keys) baseline=4a798508a4c7bfa0c592ca9da46dc10dde176dc4 ;;
    groups) baseline=49ecd88fa6e73cc02fcf3c17505f4f6b393ef626 ;;
    fallback) baseline=9b572dcc8f464e978a8f2ca23644255e68ce3252 ;;
    *) echo "usage: $0 [compiler [all|keys|groups|fallback]]" >&2; exit 2 ;;
esac
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf 'name = "algo_sort_probe"\n' > "$tmp/legacy.toml"
cp tests/references/algo_sort.hl "$tmp/app.hl"
go run tests/references/algo_sort.go > "$tmp/expected"
diff -u tests/references/algo_sort.expected "$tmp/expected"
echo "Go timing + allocations" >&2
go run tests/references/algo_sort_bench.go "$suite" > "$tmp/go"
git -C .. archive --output="$tmp/baseline.tar" "$baseline" stdlib
tar -xf "$tmp/baseline.tar" -C "$tmp"

measure() {
    revision=$1
    profile=$2
    export LEGACY_CACHE="$tmp/cache-$revision-$profile"
    "$compiler" run "$tmp/app.hl" -p "$profile" > "$tmp/output"
    diff -u "$tmp/expected" "$tmp/output"
    std="$LEGACY_CACHE/std"
    sort="$std/pkgs/algo__sort"
    list="$std/pkgs/data__list"
    opt=0
    if [ "$profile" = prod ]; then opt=3; fi
    set -- "$sort"/liblegacy_std_algo__sort-*.rlib "$list"/liblegacy_std_data__list-*.rlib
    test "$#" -eq 2
    for mode in counts timing; do
        echo "$revision $profile $mode" >&2
        rustc --edition 2024 -C opt-level="$opt" --cfg "$mode" \
            tests/references/algo_sort_bench.rs \
            --extern "legacy_std_algo__sort=$1" \
            --extern "legacy_std_data__list=$2" \
            -L "dependency=$std/runtime" -L "dependency=$list" -o "$tmp/probe"
        "$tmp/probe" "$suite" "$revision" > "$tmp/results"
        cmp "$tmp/go" "$tmp/results"
    done
}

for profile in dev prod; do
    export LEGACY_STDLIB="$tmp/stdlib"
    measure "$baseline" "$profile"
    unset LEGACY_STDLIB
    measure current "$profile"
done
