use embassy_futures::select::{Either, select};
use embassy_time::{Duration, Ticker};
use esp_println::{print, println};

use crate::{commands, config::Config, console, save::Handle};

const CLI_PROMPT: &str = "cli>";
const CLI_LOGO: &str = "cli";

const MAX_COMMANDS: usize = 32;
const MAX_PARAMETERS: usize = 10;
const MAX_PARAMETER_LEN: usize = 20;

type CmdHandler = fn(cli: &mut Cli, argc: usize, argv: &[&str]);

pub struct Cli {
    commands: [&'static str; MAX_COMMANDS],
    helps: [&'static str; MAX_COMMANDS],
    handlers: [CmdHandler; MAX_COMMANDS],
    max_cmd_len: usize,
    num_commands: usize,
    pub config: Config
}

impl Cli {
    pub fn new(config: Config) -> Self {
        let mut cli = Cli {
            commands: [""; MAX_COMMANDS],
            helps: [""; MAX_COMMANDS],
            handlers: [|_, _, _| {}; MAX_COMMANDS],
            max_cmd_len: 0,
            num_commands: 0,
            config
        };

        cli.register(
            "?",
            |cli, _, _| {
                cli.handle_help();
            },
            "Display this help message",
        );

        cli.register("display", commands::handle_display, "Display all config.");

        cli.register("baudrate", commands::handle_baudrate, "Set a custom baudrate");
        
        cli.register("reboot", commands::handle_reboot, "Reboot esp");

        cli
    }

    fn register(&mut self, cmd: &'static str, handler: CmdHandler, help: &'static str) {
        if self.num_commands < MAX_COMMANDS {
            self.commands[self.num_commands] = cmd;
            self.handlers[self.num_commands] = handler;
            self.helps[self.num_commands] = help;
            self.num_commands += 1;
            if cmd.len() > self.max_cmd_len {
                self.max_cmd_len = cmd.len();
            }
        }
    }

    // return -1 if not matched, return -2 if ambiguous
    pub fn match_prefix(&self, m: &[&str], num: usize, prefix: &str) -> i32 {
        let mut matched: i32 = -1;
        let mut found = false;
        let prefix_len = prefix.len();

        let mut has_exact_and_extended = false;
        for i in 0..num {
            let len_i = m[i].len();
            for j in 0..num {
                if i != j
                    && len_i < m[j].len()
                    && m[i][..len_i].eq_ignore_ascii_case(&m[j][..len_i])
                    && m[j].as_bytes()[len_i] == b'_'
                {
                    has_exact_and_extended = true;
                    break;
                }
            }
            if has_exact_and_extended {
                break;
            }
        }

        if has_exact_and_extended {
            for (i, s) in m.iter().enumerate().take(num) {
                if s.eq_ignore_ascii_case(prefix) {
                    return i as i32;
                }
            }
        }

        for i in 0..num {
            if m[i]
                .get(..prefix_len)
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
            {
                if found {
                    return -2;
                }

                found = true;
                matched = i as i32;
            }
        }

        return matched;
    }

    fn handle_help(&self) {
        println!("{}", CLI_LOGO);
        println!("Available commands:");
        for i in 0..self.num_commands {
            println!(
                "{:>width$}: {}",
                self.commands[i],
                self.helps[i],
                width = self.max_cmd_len + 2
            );
        }
    }

    pub fn extract_non_neg_int(&self, param: &str, mut len: usize) -> i32 {
        if len == 0 {
            len = param.len();
        }

        if len == 0 || len > param.len() {
            return -1;
        }

        let mut result: i32 = 0;
        for &byte in &param.as_bytes()[..len] {
            if !byte.is_ascii_digit() {
                return -1;
            }
            result = match result
                .checked_mul(10)
                .and_then(|r| r.checked_add((byte - b'0') as i32))
            {
                Some(r) => r,
                None => return -1,
            };
        }

        result
    }

    fn cli_extract_non_neg_string<'a>(&self, param: &'a str, mut len: usize) -> Option<&'a str> {
        if len == 0 {
            len = param.len();
        }

        let param = param.get(..len)?;

        if len >= 2 && param.starts_with('"') && param.ends_with('"') {
            return Some(&param[1..len - 1]);
        }

        Some(param)
    }

    fn cli_extract_non_neg_u16(&self, param: &str, mut len: usize) -> u16 {
        if len == 0 {
            len = param.len();
        }

        let Some(param) = param.get(..len) else {
            return 0;
        };

        let (digits, base) = match param
            .strip_prefix("0x")
            .or_else(|| param.strip_prefix("0X"))
        {
            Some(hex) => (hex, 16),
            None => (param, 10),
        };

        u16::from_str_radix(digits, base).unwrap_or(0)
    }

    fn process_cmd(&mut self, buf: &mut [char]) {
        let mut args = alloc::vec::Vec::new();

        let mut in_quotes = false;
        let mut token_start: i32 = -1;
        let len = buf.len();

        for i in 0..len {
            let token = if i < len { buf[i] } else { '\0' };

            if token == '"' {
                in_quotes = !in_quotes;
                if in_quotes && token_start == -1 {
                    token_start = (i as i32) + 1;
                } else if !in_quotes {
                    buf[i] = '\0';
                }
            } else if (token == ' ' || token == '\n' || token == '\0') && !in_quotes {
                if token_start != -1 {
                    buf[i] = '\0';
                    if args.len() < MAX_PARAMETERS {
                        let token_start = token_start as usize;
                        args.push(alloc::string::String::from_iter(
                            buf[token_start..i].iter().take_while(|&&c| c != '\0'),
                        ));
                    }
                    token_start = -1;
                }
            } else {
                if token_start == -1 && token != ' ' && token != '\n' {
                    token_start = i as i32;
                }
            }

            if token == '\0' {
                break;
            }
        }

        let mut argv: [&str; MAX_PARAMETERS] = [""; MAX_PARAMETERS];
        for (slot, arg) in argv.iter_mut().zip(&args) {
            *slot = arg;
        }
        let mut argc = args.len();

        if argc == 0 {
            return;
        }

        let cmd = argv[0];
        let m = self.match_prefix(&self.commands, self.num_commands, cmd);

        if m == -2 {
            println!("Ambigous comand.");
            return;
        } else if m == -1 {
            println!("Unkown command");
            self.handle_help();
            return;
        }

        for i in 1..argc {
            argv[i - 1] = argv[i];
        }
        argc -= 1;

        self.handlers[m as usize](self, argc, &argv[..argc]);
    }

    pub async fn cli_run(&mut self, mut console: console::ConsoleRx) {
        let mut cmd_buf = ['\0'; 256];
        let mut cmd_len = 0;
        let mut welcomed = false;
        let mut byte = [0u8; 1];
        let mut save_tick = Ticker::every(Duration::from_secs(1));

        loop {
            match select(console.read_async(&mut byte), save_tick.next()).await {
                Either::First(Ok(1)) => {}
                Either::First(_) => continue,
                Either::Second(()) => {
                    self.config.config_poll();
                    continue;
                }
            }

            if !welcomed {
                welcomed = true;
                self.handle_help();
                print!("\n{CLI_PROMPT}");
            }

            match byte[0] {
                0x08 | 0x7f => {
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        print!("\x08 \x08");
                    }
                }
                b'\r' | b'\n' => {
                    cmd_buf[cmd_len] = '\0';
                    cmd_len = 0;
                    println!();
                    self.process_cmd(&mut cmd_buf);
                    print!("{CLI_PROMPT}");
                }
                c => {
                    if cmd_len < cmd_buf.len() - 2 {
                        cmd_buf[cmd_len] = c as char;
                        print!("{}", c as char);
                        cmd_len += 1;
                    }
                }
            }
        }
    }
}

// impl Default for Cli {
//     fn default() -> Self {
//         Self::new()
//     }
// }
