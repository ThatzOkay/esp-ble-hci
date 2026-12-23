# Sourced by the other scripts: what each chip feature needs besides its Cargo.toml line.

# Chip features: the `esp32*` entries of [features] in Cargo.toml.
chip_list() {
    sed -n '/^\[features\]/,/^\[/p' "$1/Cargo.toml" | sed -n 's/^\(esp32[a-z0-9]*\) *=.*/\1/p'
}

# Rust target triple.
chip_target() {
    case $1 in
        esp32c2|esp32c3) echo riscv32imc-unknown-none-elf ;;
        esp32c5|esp32c6|esp32c61|esp32h2|esp32h4) echo riscv32imac-unknown-none-elf ;;
        esp32|esp32s2|esp32s3) echo "xtensa-$1-none-elf" ;;
        *) return 1 ;;
    esac
}

# Name ESP Web Tools expects in the manifest's `chipFamily`.
chip_family() {
    case $1 in
        esp32) echo ESP32 ;;
        esp32c2) echo ESP32-C2 ;;
        esp32c3) echo ESP32-C3 ;;
        esp32c5) echo ESP32-C5 ;;
        esp32c6) echo ESP32-C6 ;;
        esp32c61) echo ESP32-C61 ;;
        esp32h2) echo ESP32-H2 ;;
        esp32s3) echo ESP32-S3 ;;
        *) return 1 ;;
    esac
}

# Chips verified on real hardware. Everything else only compiles.
chip_tested() {
    case $1 in
        esp32c3) echo true ;;
        *) echo false ;;
    esac
}
