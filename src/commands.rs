use alloc::{string::ToString, vec};
use esp_println::println;

use crate::cli::Cli;


fn disp_baudrate(cli: &Cli) {
    println!("[Baudrate]");
    println!("Bauderate: {}", cli.config.baud_rate())
}

pub fn handle_display(cli: &mut Cli, argc: usize, argv: &[&str]) {
    let usage = "Usage: display [baudrate]".to_string();

    if argc > 1 {
        println!("{}", usage);
        return;
    }

    if argc == 0 {
        disp_baudrate(cli);
        return;
    }

    let choices = ["baudrate"];

    match cli.match_prefix(&choices, choices.len(), argv[0]) {
        0 => println!("{}", usage),
        1 => disp_baudrate(cli),
        _ => println!("{}", usage),
    };
}

pub fn handle_baudrate(cli: &mut Cli, argc: usize, argv: &[&str]) {
    let usage = "Usage: baudrate [baudrate <value>]";

    if argc > 1 {
        println!("{}", usage);
        return;
    }

    if argc == 0 {
        disp_baudrate(cli);
        return;
    }

    let baud = cli.extract_non_neg_int(argv[0], 0);

    if baud <= 0 || baud > 5_000_000 {
        println!("Baud rate must be between 1 and 5000000");
        return;
    }

    cli.config.set_bauderate(baud as u32);
}

pub fn handle_reboot(cli: &mut Cli, arc: usize, argv: &[&str]) {
    esp_hal::system::software_reset();
}