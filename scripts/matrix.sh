#!/usr/bin/env bash
# Print the CI build matrix as JSON: one entry per chip feature in Cargo.toml.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

entries=()
for chip in $(chip_list .); do
    entries+=("{\"chip\":\"$chip\",\"target\":\"$(chip_target "$chip")\"}")
done
(IFS=,; echo "[${entries[*]}]")
