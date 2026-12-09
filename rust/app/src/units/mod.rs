mod blobs;
mod dts;
mod hals;
mod ident;
mod info;
mod mods;
mod scan;

use std::process::ExitCode;

use clap::ArgMatches;

pub fn dispatch(command: &str, matches: &ArgMatches) -> Option<ExitCode> {
    match command {
        "ident" => ident::run(matches),
        "scan" => scan::run(matches),
        "info" => info::run(matches),
        "mods" => mods::run(matches),
        "hals" => hals::run(matches),
        "blobs" => blobs::run(matches),
        "dts" => dts::run(matches),
        _ => None,
    }
}
