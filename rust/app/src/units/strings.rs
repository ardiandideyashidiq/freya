use std::ffi::OsString;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use clap::ArgMatches;

use crate::core::native;

pub fn contains_ignore_ascii_case(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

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
                let v: i128 = args.get(i)?.to_string_lossy().parse().ok()?;
                min_len = v.clamp(1, usize::MAX as i128) as usize;
            }
            _ if s.starts_with("--min-len=") => {
                let v: i128 = s["--min-len=".len()..].parse().ok()?;
                min_len = v.clamp(1, usize::MAX as i128) as usize;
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

    let data = match fs::read(&elf) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("freya strings: {elf}: {e}");
            return Some(ExitCode::from(1));
        }
    };
    let needle = filter.as_bytes();
    let mut out = BufWriter::new(io::stdout().lock());
    for (off, len) in native::strings(&data, min_len) {
        let slice = &data[off..off + len];
        if contains_ignore_ascii_case(slice, needle)
            && let Ok(s) = std::str::from_utf8(slice)
        {
            let _ = writeln!(out, "{off:#010x}  {s}");
        }
    }
    let _ = out.flush();
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_case_insensitive_filter() {
        assert!(contains_ignore_ascii_case(b"hello", b""));
        assert!(contains_ignore_ascii_case(b"Freya_Key_01", b"key"));
        assert!(!contains_ignore_ascii_case(b"hi", b"longer_needle"));
        assert!(!contains_ignore_ascii_case(b"abcdef", b"xyz"));
    }
}
