#!/bin/sh
# From legacy/ after the filtered tests. Compare both libraries with one compiler.
set -eu
dest="$PWD/target/os-study"
mkdir -p "$dest"
export GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0
export GOCACHE="$dest/go-cache" GOTOOLCHAIN=local GO111MODULE=off GOPROXY=off GOSUMDB=off
baseline=f8407621246642199c339658316b06175a2daebb
ref=$(mktemp -d "$dest/base.XXXXXX")
trap 'rm -rf -- "$ref"' EXIT
git -C .. archive "$baseline" stdlib > "$ref/stdlib.tar"
tar -xf "$ref/stdlib.tar" -C "$ref"
build_fixture() (
    folder="$dest/$1"
    mkdir -p "$folder"
    cp tests/references/os/*.hl tests/references/os/legacy.toml tests/references/text_diff/allocations.rs "$folder/"
    compiler="$PWD/target/debug/legacy"
    cd "$folder"
    export LEGACY_CACHE="$folder/cache"
    for profile in dev prod; do
        for name in snapshot count; do
            "$compiler" build "$name.hl" -p "$profile" -o "$name-$profile"
        done
    done
)
LEGACY_STDLIB="$ref/stdlib" build_fixture before
LEGACY_STDLIB="$PWD/../stdlib" build_fixture after
go build -o "$dest/go-snapshot" tests/references/os/snapshot.go tests/references/os/snapshot_data.go
python3 tests/references/os/bench.py
