//! Everything that differs per chip, as plain data. To add one: a feature in
//! `Cargo.toml`, a line in each table here, and its `--target` in `.cargo/config.toml`.

/// The HCI UART's `(rx, tx)` GPIO numbers. Chips that log over USB Serial/JTAG use their
/// UART0 default pins; ESP32, S3 and C2 devkits wire UART0 to a USB-serial chip, so those
/// use other pins.
// UART2 defaults. Not free on WROVER modules (PSRAM).
#[cfg(feature = "esp32")]
pub const HCI_PINS: (u8, u8) = (16, 17);
// UART1 defaults; 43/44 go to the devkit's USB-serial chip.
#[cfg(feature = "esp32s3")]
pub const HCI_PINS: (u8, u8) = (18, 17);
#[cfg(feature = "esp32c2")]
pub const HCI_PINS: (u8, u8) = (19, 20);
#[cfg(feature = "esp32c3")]
pub const HCI_PINS: (u8, u8) = (20, 21);
#[cfg(feature = "esp32c5")]
pub const HCI_PINS: (u8, u8) = (28, 27);
#[cfg(feature = "esp32c6")]
pub const HCI_PINS: (u8, u8) = (17, 16);
#[cfg(feature = "esp32c61")]
pub const HCI_PINS: (u8, u8) = (18, 17);
#[cfg(feature = "esp32h2")]
pub const HCI_PINS: (u8, u8) = (23, 24);

/// The HCI UART's `(cts, rts)` GPIO numbers, for the `flow-control` feature.
#[cfg(all(feature = "flow-control", feature = "esp32c3"))]
pub const HCI_FLOW_PINS: (u8, u8) = (6, 7);
