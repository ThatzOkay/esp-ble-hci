
// The ESP32 and C2 have no USB Serial/JTAG port, and QEMU does not emulate it, so their
// console is UART0.
#[cfg(any(feature = "esp32", feature = "esp32c2", feature = "qemu"))]
pub type ConsoleRx = esp_hal::uart::UartRx<'static, esp_hal::Async>;
// Every other chip reads the console from its USB Serial/JTAG port.
#[cfg(not(any(feature = "esp32", feature = "esp32c2", feature = "qemu")))]
pub type ConsoleRx = esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, esp_hal::Async>;

#[cfg(feature = "esp32")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::uart_console_rx!($p, GPIO3)
    };
}

#[cfg(feature = "esp32c2")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::uart_console_rx!($p, GPIO19)
    };
}

#[cfg(any(feature = "esp32", feature = "esp32c2", feature = "qemu"))]
macro_rules! uart_console_rx {
    ($p:ident, $rx:ident) => {
        esp_hal::uart::UartRx::new($p.UART0, esp_hal::uart::Config::default().with_baudrate(115_200))
            .expect("console uart")
            .with_rx($p.$rx)
            .into_async()
    };
}

#[cfg(feature = "qemu")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::uart_console_rx!($p, GPIO20)
    };
}

#[cfg(feature = "esp32c3")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::usb_console_rx!($p, GPIO19, GPIO18)
    };
}

#[cfg(feature = "esp32s3")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::usb_console_rx!($p, GPIO20, GPIO19)
    };
}

#[cfg(feature = "esp32c5")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::usb_console_rx!($p, GPIO14, GPIO13)
    };
}

#[cfg(any(feature = "esp32c6", feature = "esp32c61"))]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::usb_console_rx!($p, GPIO13, GPIO12)
    };
}

#[cfg(feature = "esp32h2")]
macro_rules! console_rx {
    ($p:ident) => {
        crate::console::usb_console_rx!($p, GPIO27, GPIO26)
    };
}

#[cfg(not(any(feature = "esp32", feature = "esp32c2", feature = "qemu")))]
macro_rules! usb_console_rx {
    ($p:ident, $dp:ident, $dm:ident) => {
        esp_hal::usb::usb_serial_jtag::UsbSerialJtag::new(
            $p.USB_DEVICE,
            $p.$dp, // D+
            $p.$dm, // D-
            Default::default(),
        )
        .expect("console usb")
        .into_async()
        .split()
        .0
    };
}

pub(crate) use console_rx;
#[cfg(any(feature = "esp32", feature = "esp32c2", feature = "qemu"))]
pub(crate) use uart_console_rx;
#[cfg(not(any(feature = "esp32", feature = "esp32c2", feature = "qemu")))]
pub(crate) use usb_console_rx;
