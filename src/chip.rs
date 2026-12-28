/// `(rx, tx)`
#[cfg(feature = "esp32")]
pub const HCI_PINS: (u8, u8) = (16, 17);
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

#[cfg(all(feature = "flow-control", feature = "esp32c3"))]
pub const HCI_FLOW_PINS: (u8, u8) = (6, 7); // (cts, rts)
