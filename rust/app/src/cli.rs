use std::ffi::OsString;

use clap::{Arg, Command, value_parser};

/// The command `units::dispatch` gets when argv names no subcommand.
pub const ROOT: &str = "app";

fn rest() -> Arg {
    Arg::new("args")
        .num_args(0..)
        .trailing_var_arg(true)
        .allow_hyphen_values(true)
        .value_parser(value_parser!(OsString))
}

fn passthrough_subcommand(name: &'static str) -> Command {
    Command::new(name)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(rest())
}

/// Routes argv to a command. Anything this parser rejects runs the original, so it never
/// has to match every way the original accepts its arguments.
pub fn command() -> Command {
    Command::new(ROOT)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .subcommand(passthrough_subcommand("ident"))
        .subcommand(passthrough_subcommand("scan"))
        .subcommand(passthrough_subcommand("info"))
        .subcommand(passthrough_subcommand("mods"))
        .subcommand(passthrough_subcommand("hals"))
        .subcommand(passthrough_subcommand("blobs"))
        .subcommand(passthrough_subcommand("dts"))
        .subcommand(passthrough_subcommand("lk"))
        .subcommand(passthrough_subcommand("bringup"))
        .subcommand(passthrough_subcommand("decrypt"))
        .subcommand(passthrough_subcommand("strings"))
        .subcommand(passthrough_subcommand("hunt"))
        .subcommand(passthrough_subcommand("panel"))
        .arg(rest())
}
