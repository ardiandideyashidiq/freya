pub mod blobs;
pub mod bringup;
pub mod decrypt;
pub mod dts;
pub mod hals;
pub mod hunt;
pub mod ident;
pub mod info;
pub mod lk;
pub mod mods;
pub mod panel;
pub mod scan;
pub mod strings;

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
        "lk" => lk::run(matches),
        "bringup" => bringup::run(matches),
        "decrypt" => decrypt::run(matches),
        "strings" => strings::run(matches),
        "hunt" => hunt::run(matches),
        "panel" => panel::run(matches),
        _ => None,
    }
}
