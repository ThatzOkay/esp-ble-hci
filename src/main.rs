//! An ESP32 (C3, C6 or H2) as a Bluetooth controller on a UART.
//!
//! The radio's HCI interface and the UART carry the same H4 byte stream (a
//! packet-type byte, then the HCI packet), so this is a transparent pipe: the
//! host (the NanoKVM, `hci_uart` line discipline or a user-space stack) sees a
//! plain H4 controller. Logs go to the USB Serial/JTAG port, not the UART.
#![no_std]
#![no_main]
// The QEMU build has no HCI pipe.
#![cfg_attr(feature = "qemu", allow(dead_code, unused_imports))]

extern crate alloc;

mod chip;
mod cli;
mod commands;
mod config;
mod console;
mod save;

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use esp_backtrace as _;
#[cfg(feature = "flow-control")]
use esp_hal::uart::{CtsConfig, HwFlowControl, RtsConfig};
use esp_hal::{
    Config,
    flash::Flash,
    gpio::AnyPin,
    timer::timg::TimerGroup,
    uart::{self, Uart},
};
use esp_println::println;
use esp_radio::ble::controller::BleConnector;

use crate::{cli::Cli, config::Config as AppConfig};

esp_bootloader_esp_idf::esp_app_desc!();

/// An H4 packet is at most 1 + 4 + 251 bytes (ACL); round up.
const BUF: usize = 512;

/// QEMU: only the config and the CLI, there is no radio to talk to.
#[cfg(feature = "qemu")]
#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(Config::default());

    esp_alloc::heap_allocator!(size: 36 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    let flash = Flash::new(peripherals.FLASH, Default::default()).expect("flash");
    let config = AppConfig::config_init(flash);

    println!("esp-ble-hci: QEMU build, CLI on UART0");

    spawner.spawn(cli_task(console::console_rx!(peripherals), config).unwrap());
}

#[cfg(not(feature = "qemu"))]
#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(Config::default());

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 64 * 1024);
    esp_alloc::heap_allocator!(size: 36 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    let mut ble = BleConnector::new(peripherals.BT, Default::default()).expect("ble init");

    #[cfg(feature = "selftest")]
    selftest(&mut ble).await;

    let flash = Flash::new(peripherals.FLASH, Default::default()).expect("flash");
    let config = AppConfig::config_init(flash);
    let baud = config.baud_rate();

    let (rx_gpio, tx_gpio) = chip::HCI_PINS;
    // SAFETY: nothing else in this firmware uses these two GPIOs.
    let (rx_pin, tx_pin) = unsafe { (AnyPin::steal(rx_gpio), AnyPin::steal(tx_gpio)) };
    let uart_config = uart::Config::default().with_baudrate(baud);
    #[cfg(feature = "flow-control")]
    let uart_config = uart_config.with_hw_flow_ctrl(HwFlowControl {
        cts: CtsConfig::Enabled,
        rts: RtsConfig::Enabled(100),
    });
    let uart = Uart::new(peripherals.UART1, uart_config)
        .expect("uart config")
        .with_rx(rx_pin)
        .with_tx(tx_pin);
    #[cfg(feature = "flow-control")]
    let uart = {
        let (cts_gpio, rts_gpio) = chip::HCI_FLOW_PINS;
        // SAFETY: nothing else in this firmware uses these two GPIOs.
        let (cts, rts) = unsafe { (AnyPin::steal(cts_gpio), AnyPin::steal(rts_gpio)) };
        println!("esp-ble-hci: flow control CTS=GPIO{cts_gpio} RTS=GPIO{rts_gpio}");
        uart.with_cts(cts).with_rts(rts)
    };
    let (mut rx, mut tx) = uart.into_async().split();

    println!("esp-ble-hci: HCI/H4 pipe up, UART1 RX=GPIO{rx_gpio} TX=GPIO{tx_gpio} at {baud} baud");

    spawner.spawn(cli_task(console::console_rx!(peripherals), config).unwrap());

    let mut from_host = [0u8; BUF];
    let mut from_radio = [0u8; BUF];
    loop {
        match select(rx.read_async(&mut from_host), ble.read_async(&mut from_radio)).await {
            Either::First(Ok(n)) => {
                #[cfg(feature = "trace")]
                println!("host->radio {n} bytes: {:02x?}", &from_host[..n.min(16)]);
                if let Err(e) = ble.write_async(&from_host[..n]).await {
                    println!("host->radio write error: {:?}", e);
                }
            }
            Either::First(Err(e)) => println!("uart rx error: {:?}", e),
            Either::Second(Ok(n)) => {
                #[cfg(feature = "trace")]
                println!("radio->host {n} bytes: {:02x?}", &from_radio[..n.min(16)]);
                let mut rest = &from_radio[..n];
                while !rest.is_empty() {
                    match tx.write_async(rest).await {
                        Ok(written) => rest = &rest[written..],
                        Err(e) => {
                            println!("radio->host write error: {:?}", e);
                            break;
                        }
                    }
                }
            }
            Either::Second(Err(e)) => println!("radio read error: {:?}", e),
        }
    }
}

#[embassy_executor::task]
async fn cli_task(console: console::ConsoleRx, config: AppConfig) {
    let mut cli = Cli::new(config);
    cli.cli_run(console).await;
}

/// Walk the H4 packets in `buf` (event packets only) and call `f(event code, parameters)`.
#[cfg(feature = "selftest")]
fn for_each_event(mut buf: &[u8], mut f: impl FnMut(u8, &[u8])) {
    while buf.len() >= 3 && buf[0] == 0x04 {
        let len = buf[2] as usize;
        if buf.len() < 3 + len {
            break;
        }
        f(buf[1], &buf[3..3 + len]);
        buf = &buf[3 + len..];
    }
}

/// HCI Reset, then a 10 s LE scan; print the command results and count advertising reports.
#[cfg(feature = "selftest")]
async fn selftest(ble: &mut BleConnector<'_>) {
    use embassy_time::{Duration, Instant, with_timeout};

    let mut buf = [0u8; BUF];
    let commands: [(&str, &[u8]); 3] = [
        ("reset", &[0x01, 0x03, 0x0c, 0x00]),
        (
            "set scan params",
            &[
                0x01, 0x0b, 0x20, 0x07, 0x00, 0x10, 0x00, 0x10, 0x00, 0x00, 0x00,
            ],
        ),
        ("scan enable", &[0x01, 0x0c, 0x20, 0x02, 0x01, 0x00]),
    ];
    for (name, cmd) in commands {
        ble.write_async(cmd).await.expect("hci write");
        match with_timeout(Duration::from_secs(2), ble.read_async(&mut buf)).await {
            Ok(Ok(n)) => println!("selftest {name}: {:02x?}", &buf[..n]),
            other => println!("selftest {name}: no answer ({:?})", other.is_err()),
        }
    }

    let start = Instant::now();
    let (mut reports, mut other) = (0u32, 0u32);
    while start.elapsed() < Duration::from_secs(10) {
        if let Ok(Ok(n)) = with_timeout(Duration::from_secs(1), ble.read_async(&mut buf)).await {
            for_each_event(&buf[..n], |code, params| {
                // 0x3e = LE Meta event, subevent 0x02 = LE Advertising Report
                if code == 0x3e && params.first() == Some(&0x02) {
                    reports += 1;
                } else {
                    other += 1;
                }
            });
        }
    }
    println!("selftest: {reports} advertising reports, {other} other events in 10 s");
}
