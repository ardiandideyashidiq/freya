use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use rayon::prelude::*;

use crate::core::native;

#[derive(Debug, Clone, Default)]
pub struct Module {
    pub name: String,
    #[expect(dead_code, reason = "kept for Module parity with mods.py")]
    pub path: String,
    pub compats: Vec<String>,
    pub depends: Vec<String>,
    pub firmware: Vec<String>,
    pub vermagic: String,
    pub description: String,
}

pub fn parse(raw: &[u8], mut mod_info: Module) -> Module {
    for item in raw.split(|&b| b == 0) {
        let s = String::from_utf8_lossy(item);
        let Some((key, val)) = s.split_once('=') else {
            continue;
        };
        if key == "alias"
            && let Some(rest) = val.strip_prefix("of:N*T*C")
        {
            let compat = rest.strip_suffix("C*").unwrap_or(rest).to_owned();
            if !mod_info.compats.contains(&compat) {
                mod_info.compats.push(compat);
            }
        } else if key == "depends" && !val.is_empty() {
            mod_info.depends = val.split(',').map(str::to_owned).collect();
        } else if key == "firmware" {
            mod_info.firmware.push(val.to_owned());
        } else if key == "vermagic" {
            mod_info.vermagic = val.to_owned();
        } else if key == "description" && mod_info.description.is_empty() {
            mod_info.description = val.to_owned();
        } else if key == "name" {
            mod_info.name = val.to_owned();
        }
    }
    mod_info
}

pub fn modinfo(path: &Path) -> Module {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.strip_suffix(".ko").unwrap_or(n))
        .unwrap_or("")
        .to_owned();
    let path_str = path.to_string_lossy().into_owned();
    let raw = fs::read(path).unwrap_or_default();
    let sec = native::elf_section(&raw, ".modinfo").unwrap_or(&[]);
    parse(
        sec,
        Module {
            name,
            path: path_str,
            ..Default::default()
        },
    )
}

fn walk_ko(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            walk_ko(&path, out);
        } else if ft.is_file() && path.extension().and_then(|e| e.to_str()) == Some("ko") {
            out.push(path);
        }
    }
}

pub fn scan(root: &str) -> Vec<Module> {
    let mut paths = Vec::new();
    walk_ko(Path::new(root), &mut paths);
    let mut out: Vec<Module> = paths.par_iter().map(|p| modinfo(p)).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn by_compat(mods: &[Module]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for m in mods {
        for c in &m.compats {
            let names = out.entry(c.clone()).or_default();
            if !names.contains(&m.name) {
                names.push(m.name.clone());
            }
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

    let mut dir: Option<String> = None;
    let mut fw = false;
    for a in args {
        let s = a.to_string_lossy();
        if s == "--fw" {
            fw = true;
        } else if s.starts_with('-') {
            return None;
        } else if dir.is_none() {
            dir = Some(s.into_owned());
        } else {
            return None;
        }
    }
    let dir = dir?;

    let found = scan(&dir);
    let magics: BTreeSet<&str> = found.iter().map(|m| m.vermagic.as_str()).collect();
    let mut out = BufWriter::new(io::stdout().lock());
    for magic in magics {
        let count = found.iter().filter(|m| m.vermagic == magic).count();
        let _ = writeln!(out, "vermagic {magic}  ({count} modules)");
    }
    let _ = writeln!(out);
    for m in &found {
        if fw && m.firmware.is_empty() {
            continue;
        }
        let line = format!("{}  {}", m.name, m.description);
        let _ = writeln!(out, "{}", line.trim_end());
        if !m.compats.is_empty() {
            let _ = writeln!(out, "    of:  {}", m.compats.join(" "));
        }
        if !m.firmware.is_empty() {
            let _ = writeln!(out, "    fw:  {}", m.firmware.join(" "));
        }
        if !m.depends.is_empty() && !fw {
            let _ = writeln!(out, "    dep: {}", m.depends.join(" "));
        }
    }
    let _ = out.flush();
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_modinfo_fields() {
        let raw = b"name=mtk_panel\0vermagic=6.1.25 SMP\0description=Panel driver\0alias=of:N*T*Cvendor,panel-a\0alias=of:N*T*Cvendor,panel-aC*\0depends=drm,dsi\0firmware=panel.bin\0";
        let m = parse(raw, Module::default());
        assert_eq!(m.name, "mtk_panel");
        assert_eq!(m.vermagic, "6.1.25 SMP");
        assert_eq!(m.description, "Panel driver");
        assert_eq!(m.compats, vec!["vendor,panel-a"]);
        assert_eq!(m.depends, vec!["drm", "dsi"]);
        assert_eq!(m.firmware, vec!["panel.bin"]);
    }
}
