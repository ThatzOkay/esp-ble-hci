#!/usr/bin/env bash
# Build the firmware for one chip.
# Usage: scripts/build.sh <chip feature> [extra cargo args, e.g. --features selftest]
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

chip=${1:?usage: scripts/build.sh <chip> [cargo args]}
shift
target=$(chip_target "$chip") || { echo "$chip: no target in scripts/chips.sh" >&2; exit 1; }

jobs=$(( $(nproc) - 4 ))
(( jobs < 1 )) && jobs=1

toolchain=()
args=()
case $target in
    # Xtensa: needs the `esp` toolchain (espup) and a core built from source.
    xtensa-*)
        toolchain=(+esp)
        args=(-Zbuild-std=core,alloc)
        [ -f "$HOME/export-esp.sh" ] && . "$HOME/export-esp.sh"
        ;;
esac

# One target dir per chip: chips sharing a target would overwrite each other's binary.
cargo "${toolchain[@]}" build --release -j"$jobs" --no-default-features \
    --features "$chip" --target "$target" --target-dir "target/$chip" "${args[@]}" "$@"
echo "ok: target/$chip/$target/release/esp-ble-hci"
