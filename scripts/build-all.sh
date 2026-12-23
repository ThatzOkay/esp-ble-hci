#!/usr/bin/env bash
# Build the firmware once per chip feature found in Cargo.toml.
# Usage: scripts/build-all.sh [extra cargo args, e.g. --features selftest]
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

failed=()
for chip in $(chip_list .); do
    echo "== $chip ($(chip_target "$chip"))"
    scripts/build.sh "$chip" "$@" || failed+=("$chip")
done

if (( ${#failed[@]} )); then
    echo "FAILED: ${failed[*]}"
    exit 1
fi
echo "all chips built"
