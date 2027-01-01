#!/bin/sh
# From legacy/, after cargo soft -- os_port::
set -eu
dest="$PWD/target/os-reads"
mkdir -p "$dest"
compiler="$PWD/target/debug/legacy"
export GOCACHE="$PWD/target/os-study/go-cache" GOTOOLCHAIN=local GO111MODULE=off GOPROXY=off GOSUMDB=off
cp ../examples/os_lookup/lookup.hl tests/references/os/legacy.toml \
    tests/references/os/reads.hl tests/references/os/count_reads.hl \
    tests/references/text_diff/allocations.rs "$dest/"
(
    cd "$dest"
    export LEGACY_CACHE="$dest/cache"
    unset LEGACY_STDLIB
    for profile in dev prod; do
        for program in reads count_reads; do
            "$compiler" build "$program.hl" -p "$profile" -o "$program-$profile"
        done
    done
)
go build -o "$dest/reads-go" tests/references/os/reads.go tests/references/os/snapshot_data.go
python3 tests/references/os/reads.py "$@"
