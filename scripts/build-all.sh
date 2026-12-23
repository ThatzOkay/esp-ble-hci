#!/usr/bin/env bash
# Build the firmware once per chip feature found in Cargo.toml, each with its own target.
# Usage: scripts/build-all.sh [extra cargo args, e.g. --features selftest]
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

jobs=$(( $(nproc) - 4 ))
(( jobs < 1 )) && jobs=1

failed=()
for chip in $(chip_list .); do
    target=$(chip_target "$chip") || { echo "== $chip: no target in scripts/chips.sh"; failed+=("$chip"); continue; }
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
    echo "== $chip ($target)"
    if cargo "${toolchain[@]}" build --release -j"$jobs" --no-default-features \
        --features "$chip" --target "$target" --target-dir "target/$chip" "${args[@]}" "$@"; then
        echo "   ok: target/$chip/$target/release/esp-ble-hci"
    else
        failed+=("$chip")
    fi
done

if (( ${#failed[@]} )); then
    echo "FAILED: ${failed[*]}"
    exit 1
fi
echo "all chips built"
