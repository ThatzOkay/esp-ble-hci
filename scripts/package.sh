#!/usr/bin/env bash
# Turn the per-chip builds into the static web installer in dist/:
#   dist/<chip>.bin    merged image (bootloader + partition table + app), flashed at offset 0
#   dist/manifest.json ESP Web Tools manifest with one build per chip family
#   dist/chips.json    pins and test status per chip, for the page's table
#   dist/index.html    the installer page
# Run scripts/build-all.sh first. Needs `espflash` (and ~/export-esp.sh for Xtensa chips).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist
mkdir dist

builds=()
chips_json=()
for chip in $(chip_list .); do
    target=$(chip_target "$chip")
    elf=target/$chip/$target/release/esp-ble-hci
    [ -f "$elf" ] || { echo "missing $elf: run scripts/build-all.sh first" >&2; exit 1; }
    [ -f "$HOME/export-esp.sh" ] && . "$HOME/export-esp.sh"

    # The merged image starts at flash offset 0; padding is skipped to keep the download small.
    espflash save-image --chip "$chip" --merge --skip-padding --flash-size 4mb "$elf" "dist/$chip.bin"

    family=$(chip_family "$chip")
    builds+=("{\"chipFamily\":\"$family\",\"parts\":[{\"path\":\"$chip.bin\",\"offset\":0}]}")

    # `(rx, tx)` of this chip's `#[cfg(feature = "<chip>")]` line in src/chip.rs.
    pins=$(awk -v f="feature = \"$chip\"" 'index($0, f) { getline; print; exit }' src/chip.rs)
    rx=$(sed -n 's/.*= (\([0-9]*\), *[0-9]*);.*/\1/p' <<<"$pins")
    tx=$(sed -n 's/.*= ([0-9]*, *\([0-9]*\));.*/\1/p' <<<"$pins")
    [ -n "$rx" ] && [ -n "$tx" ] || { echo "no HCI_PINS for $chip in src/chip.rs" >&2; exit 1; }
    chips_json+=("{\"chip\":\"$family\",\"rx\":$rx,\"tx\":$tx,\"tested\":$(chip_tested "$chip")}")
done

join() { local IFS=,; echo "$*"; }
printf '{"name":"esp-ble-hci","version":"%s","new_install_prompt_erase":false,"builds":[%s]}\n' \
    "$version" "$(join "${builds[@]}")" >dist/manifest.json
printf '[%s]\n' "$(join "${chips_json[@]}")" >dist/chips.json
cp web/index.html dist/index.html
ls -la dist
