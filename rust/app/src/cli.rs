use std::ffi::OsString;

use clap::{Arg, Command, value_parser};

fn rest() -> Arg {
    Arg::new("args")
        .num_args(0..)
        .trailing_var_arg(true)
        .allow_hyphen_values(true)
        .value_parser(value_parser!(OsString))
}

fn sub(name: &'static str, about: &'static str) -> Command {
    Command::new(name).about(about).arg(rest())
}

pub fn command() -> Command {
    Command::new("freya")
        .version("0.1.0")
        .about("RE toolkit for Transsion (itel/Tecno/Infinix) firmware dumps")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(sub("scan", "map a firmware dump"))
        .subcommand(sub("ident", "identify blobs"))
        .subcommand(sub("hunt", "static crypto analysis of ELFs"))
        .subcommand(sub("strings", "filtered ASCII strings of an ELF"))
        .subcommand(sub("decrypt", "decrypt a blob"))
        .subcommand(sub("bringup", "kernel config + symtab for GKI bringup"))
        .subcommand(sub("dts", "decompile a dtb, list compatible strings"))
        .subcommand(sub("lk", "MTK LK/bl2_ext images and panel init tables"))
        .subcommand(sub(
            "panel",
            "trace a panel .ko function (DSI, GPIO, delays)",
        ))
        .subcommand(sub("mods", "kernel module inventory from .modinfo"))
        .subcommand(sub("hals", "vendor HALs and the binaries serving them"))
        .subcommand(sub("blobs", "vendor blob closure over DT_NEEDED"))
        .subcommand(sub("info", "device identity across partitions"))
        .subcommand(Command::new("mcp").about("run local stdio MCP server"))
        .subcommand(sub(
            "setup",
            "auto-configure freya MCP for local coding agents",
        ))
}
