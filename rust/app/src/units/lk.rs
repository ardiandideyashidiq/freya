use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use clap::ArgMatches;

const MTK_MAGIC: u32 = 0x5888_1688;
const HDR_SIZE: usize = 0x200;
const ENTRY: usize = 128;
const DELAY: u32 = 0xfffc;
const END: u32 = 0xfffd;
const MAX_PARAMS: usize = ENTRY - 5;

#[derive(Debug, Clone)]
pub struct Part {
    pub offset: usize,
    pub name: String,
    pub size: usize,
    pub load: u32,
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let load = if self.load == 0xffff_ffff {
            "any".to_owned()
        } else {
            format!("{:#x}", self.load)
        };
        write!(
            f,
            "{:#010x}  {:<14} {:>9}  load={load}",
            self.offset, self.name, self.size
        )
    }
}

#[derive(Debug, Clone)]
pub struct Cmd {
    pub cmd: u32,
    pub data: Vec<u8>,
}

impl Cmd {
    pub fn generic(&self) -> bool {
        self.cmd > 0xaf
    }
}

impl fmt::Display for Cmd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.cmd == DELAY {
            let ms = self.data.first().copied().unwrap_or(0);
            return write!(f, "delay {ms} ms");
        }
        if (0xfffa..0xffff).contains(&self.cmd) {
            return write!(f, "flag {:#x} {}", self.cmd, hex_spaced(&self.data));
        }
        let kind = if self.generic() { "gen" } else { "dcs" };
        let hex = hex_spaced(&self.data);
        let line = format!("{kind} {:02x} {hex}", self.cmd);
        write!(f, "{}", line.trim_end())
    }
}

fn hex_spaced(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone)]
pub struct Table {
    pub offset: usize,
    pub cmds: Vec<Cmd>,
}

pub fn parts(data: &[u8]) -> Vec<Part> {
    let mut out = Vec::new();
    let magic = MTK_MAGIC.to_le_bytes();
    let mut off = 0;
    while let Some(rel) = data[off..].windows(4).position(|w| w == magic) {
        off += rel;
        if off + 0x30 <= data.len() {
            let size =
                u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]])
                    as usize;
            let raw_name = &data[off + 8..off + 40];
            let nul = raw_name.iter().position(|&b| b == 0).unwrap_or(32);
            let name = String::from_utf8_lossy(&raw_name[..nul]).into_owned();
            let load = u32::from_le_bytes([
                data[off + 40],
                data[off + 41],
                data[off + 42],
                data[off + 43],
            ]);
            if !name.is_empty() && name.chars().all(|c| !c.is_control()) {
                out.push(Part {
                    offset: off,
                    name,
                    size,
                    load,
                });
            }
        }
        off += 4;
    }
    out
}

pub fn owner(parts_: &[Part], offset: usize) -> &str {
    for p in parts_ {
        if p.offset + HDR_SIZE <= offset && offset < p.offset + HDR_SIZE + p.size {
            return &p.name;
        }
    }
    "?"
}

fn parse_entry(data: &[u8], off: usize) -> Option<Cmd> {
    if off + ENTRY > data.len() {
        return None;
    }
    let cmd = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
    let n = data[off + 4] as usize;
    let (used, val) = if (0xfffa..0xffff).contains(&cmd) {
        (5, vec![n as u8])
    } else if cmd <= 0xff && n <= MAX_PARAMS && (cmd != 0 || n != 0) {
        (5 + n, data[off + 5..off + 5 + n].to_vec())
    } else {
        return None;
    };
    if data[off + used..off + ENTRY].iter().any(|&b| b != 0) {
        return None;
    }
    Some(Cmd { cmd, data: val })
}

fn valid_entry_cmd(data: &[u8], off: usize) -> Option<u32> {
    if off + ENTRY > data.len() {
        return None;
    }
    let cmd = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
    let n = data[off + 4] as usize;
    let used = if (0xfffa..0xffff).contains(&cmd) {
        5
    } else if cmd <= 0xff && n <= MAX_PARAMS && (cmd != 0 || n != 0) {
        5 + n
    } else {
        return None;
    };
    if data[off + used..off + ENTRY].iter().any(|&b| b != 0) {
        return None;
    }
    Some(cmd)
}

pub fn lcm_tables(data: &[u8], min_cmds: usize) -> Vec<Table> {
    let mut out = Vec::new();
    if data.len() < ENTRY {
        return out;
    }
    let last = data.len() - ENTRY;
    let mut off = 0;
    while off <= last {
        if data[off + 2] != 0
            || data[off + 3] != 0
            || data[off + 124..off + 128].iter().any(|&b| b != 0)
        {
            off += 4;
            continue;
        }
        let mut count = 0;
        let mut has_low_cmd = false;
        let mut p = off;
        while let Some(cmd) = valid_entry_cmd(data, p) {
            if cmd == END {
                break;
            }
            if cmd <= 0xff {
                has_low_cmd = true;
            }
            count += 1;
            p += ENTRY;
        }
        if count >= min_cmds && has_low_cmd {
            let cmds = (0..count)
                .filter_map(|i| parse_entry(data, off + i * ENTRY))
                .collect();
            out.push(Table { offset: off, cmds });
            off = p;
        } else {
            off += 4;
        }
    }
    out
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut image: Option<String> = None;
    let mut summary = false;
    for a in args {
        let s = a.to_string_lossy();
        if s == "--summary" {
            summary = true;
        } else if s.starts_with('-') {
            return None;
        } else if image.is_none() {
            image = Some(s.into_owned());
        } else {
            return None;
        }
    }
    let image = image?;

    let data = match fs::read(&image) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("freya lk: {image}: {e}");
            return Some(ExitCode::from(1));
        }
    };
    let ps = parts(&data);
    let mut out = BufWriter::new(io::stdout().lock());
    for p in &ps {
        let _ = writeln!(out, "{p}");
    }
    if ps.is_empty() {
        let _ = writeln!(
            out,
            "no MTK image header (0x58881688), scanning the whole file"
        );
    }
    let tables = lcm_tables(&data, 8);
    for t in &tables {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "LCM_setting_table @ {:#x} in {}, {} entries",
            t.offset,
            owner(&ps, t.offset),
            t.cmds.len()
        );
        if !summary {
            for c in &t.cmds {
                let _ = writeln!(out, "  {c}");
            }
        }
    }
    if tables.is_empty() {
        let _ = writeln!(out, "no LCM_setting_table found");
    }
    let _ = out.flush();
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_parts_and_lcm_table() {
        let mut buf = vec![0u8; HDR_SIZE + ENTRY * 9];
        buf[0..4].copy_from_slice(&MTK_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&((ENTRY * 9) as u32).to_le_bytes());
        buf[8..10].copy_from_slice(b"lk");
        buf[40..44].copy_from_slice(&0x4c40_0000u32.to_le_bytes());
        buf[HDR_SIZE - 1] = 0xff;

        for i in 0..8 {
            let off = HDR_SIZE + i * ENTRY;
            buf[off] = 0x11;
            buf[off + 4] = 1;
            buf[off + 5] = i as u8;
        }
        let end_off = HDR_SIZE + 8 * ENTRY;
        buf[end_off..end_off + 4].copy_from_slice(&END.to_le_bytes());

        let ps = parts(&buf);
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0].name, "lk");
        let tables = lcm_tables(&buf, 8);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].cmds.len(), 8);
        assert_eq!(owner(&ps, tables[0].offset), "lk");
    }
}
