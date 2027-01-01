#!/bin/sh
set -eu
dest="$PWD/target/os-study/check"
mkdir -p "$dest"
compiler="$PWD/target/debug/legacy"
export GOCACHE="$PWD/target/os-study/go-cache" GOTOOLCHAIN=local GO111MODULE=off GOPROXY=off GOSUMDB=off
cp tests/references/os/*.hl tests/references/os/legacy.toml "$dest/"
for scenario in fixture foundation expand process_spec; do
    case "$scenario" in
        fixture) reference=check ;;
        foundation) reference=check-foundation ;;
        expand) reference=expand ;;
        process_spec) reference=process_policy ;;
    esac
    for profile in dev prod; do
        (cd "$dest" && LEGACY_CACHE="$dest/cache" "$compiler" build "$scenario.hl" -p "$profile" -o "$scenario-$profile")
    done
    go run "tests/references/os/$reference.go" "$dest/$scenario-dev" "$dest/$scenario-prod"
done
