mod ident;
mod info;
mod scan;

use std::process::ExitCode;

use clap::ArgMatches;

pub fn dispatch(command: &str, matches: &ArgMatches) -> Option<ExitCode> {
    match command {
        "ident" => ident::run(matches),
        "scan" => scan::run(matches),
        "info" => info::run(matches),
        _ => None,
    }
}
