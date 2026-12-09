use std::ffi::{OsStr, OsString};
use std::fs;
use std::process::ExitCode;

use clap::ArgMatches;

use crate::core::native;

pub fn strings(path: &str, pattern: &str, min_len: usize) -> Result<Vec<(usize, String)>, String> {
    let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let needle = pattern.to_ascii_lowercase();
    let mut out = Vec::new();
    for (off, len) in native::strings(&data, min_len) {
        let s = std::str::from_utf8(&data[off..off + len]).unwrap_or("");
        if needle.is_empty() || s.to_ascii_lowercase().contains(&needle) {
            out.push((off, s.to_owned()));
        }
    }
    Ok(out)
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_STRINGS").as_deref() == Some(OsStr::new("original")) {
        return None;
    }
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();
    if args.iter().any(|a| *a == "-h" || *a == "--help") {
        return None;
    }

    let mut elf: Option<String> = None;
    let mut filter = String::new();
    let mut min_len: usize = 6;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "-f" | "--filter" => {
                i += 1;
                filter = args.get(i)?.to_string_lossy().into_owned();
            }
            _ if s.starts_with("--filter=") => {
                filter = s["--filter=".len()..].to_owned();
            }
            "--min-len" | "--min" => {
                i += 1;
                min_len = args.get(i)?.to_string_lossy().parse().ok()?;
            }
            _ if s.starts_with("--min-len=") => {
                min_len = s["--min-len=".len()..].parse().ok()?;
            }
            _ if s.starts_with('-') => return None,
            _ => {
                if elf.is_none() {
                    elf = Some(s.into_owned());
                } else {
                    return None;
                }
            }
        }
        i += 1;
    }
    let elf = elf?;

    match strings(&elf, &filter, min_len) {
        Ok(rows) => {
            for (off, s) in rows {
                println!("{off:#010x}  {s}");
            }
            Some(ExitCode::SUCCESS)
        }
        Err(e) => {
            eprintln!("freya strings: {e}");
            Some(ExitCode::from(1))
        }
    }
}
