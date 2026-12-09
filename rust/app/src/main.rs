mod cli;
mod core;
mod mcp;
mod setup;
mod units;

use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().collect();
    match cli::command().try_get_matches_from(&argv) {
        Ok(matches) => {
            let Some((command, sub)) = matches.subcommand() else {
                eprintln!("freya: a subcommand is required (try --help)");
                return ExitCode::from(2);
            };
            if command == "mcp" {
                return mcp::run();
            }
            let dispatched = if command == "setup" {
                setup::run(sub)
            } else {
                units::dispatch(command, sub)
            };
            match dispatched {
                Some(code) => code,
                None => {
                    eprintln!("freya {command}: invalid arguments (try `freya {command} --help`)");
                    ExitCode::from(2)
                }
            }
        }
        Err(err) => {
            let code = if err.use_stderr() { 2 } else { 0 };
            let _ = err.print();
            ExitCode::from(code)
        }
    }
}
