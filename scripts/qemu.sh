#!/usr/bin/env bash
# Build the QEMU variant (no radio, CLI on UART0) and boot it.
# Usage: scripts/qemu.sh [extra qemu args, e.g. -s -S]     Quit with Ctrl-A then X.
# Needs `espflash` and Espressif's QEMU (github.com/espressif/qemu releases, riscv32 build);
# point QEMU_ESP at its qemu-system-riscv32 if it is elsewhere.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

qemu=${QEMU_ESP:-$HOME/.local/share/esp-qemu/qemu/bin/qemu-system-riscv32}
[ -x "$qemu" ] || { echo "no Espressif QEMU at $qemu" >&2; exit 1; }

jobs=$(( $(nproc) - 4 ))
(( jobs < 1 )) && jobs=1

target=riscv32imc-unknown-none-elf
cargo build --release -j"$jobs" --no-default-features --features qemu \
    --target "$target" --target-dir target/qemu

image=target/qemu/flash.bin
espflash save-image --chip esp32c3 --merge --flash-size 4mb \
    "target/qemu/$target/release/esp-ble-hci" "$image"

exec "$qemu" -nographic -icount 3 -machine esp32c3 \
    -drive "file=$image,if=mtd,format=raw" "$@"
