#!/usr/bin/env bash
# Package the builds into the static web installer in dist/.
#   scripts/package.sh chip <chip>   merge one chip's build into dist/<chip>.bin (flashed at offset 0)
#   scripts/package.sh site          with every dist/<chip>.bin present, write manifest.json,
#                                    chips.json and index.html
#   scripts/package.sh               both, for every chip (local use; run scripts/build-all.sh first)
# Needs `espflash` (and ~/export-esp.sh for Xtensa chips).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
. scripts/chips.sh

package_chip() {
    local chip=$1 target elf
    target=$(chip_target "$chip")
    elf=target/$chip/$target/release/esp-ble-hci
    [ -f "$elf" ] || { echo "missing $elf: run scripts/build.sh $chip first" >&2; exit 1; }
    [ -f "$HOME/export-esp.sh" ] && . "$HOME/export-esp.sh"
    mkdir -p dist
    # Padding is skipped to keep the download small.
    espflash save-image --chip "$chip" --merge --skip-padding --flash-size 4mb "$elf" "dist/$chip.bin"
}

package_site() {
    local version chip family pins rx tx builds=() chips_json=()
    version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
    for chip in $(chip_list .); do
        [ -f "dist/$chip.bin" ] || { echo "missing dist/$chip.bin" >&2; exit 1; }
        family=$(chip_family "$chip")
        builds+=("{\"chipFamily\":\"$family\",\"parts\":[{\"path\":\"$chip.bin\",\"offset\":0}]}")

        # `(rx, tx)` on the line after this chip's `#[cfg(feature = "<chip>")]` in src/chip.rs.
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
}

case ${1:-all} in
    chip) package_chip "${2:?usage: scripts/package.sh chip <chip>}" ;;
    site) package_site ;;
    all)
        rm -rf dist
        for chip in $(chip_list .); do package_chip "$chip"; done
        package_site
        ;;
    *) echo "usage: scripts/package.sh [chip <chip> | site]" >&2; exit 1 ;;
esac
