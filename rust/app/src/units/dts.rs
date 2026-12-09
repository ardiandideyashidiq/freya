use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::ArgMatches;
use rayon::prelude::*;

use crate::core::native;

use super::mods;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compat {
    pub string: String,
    pub count: usize,
}

pub fn decompile(dtb_path: &str) -> Result<String, String> {
    let dts_path = match dtb_path.rsplit_once('.') {
        Some((stem, _)) => format!("{stem}.dts"),
        None => format!("{dtb_path}.dts"),
    };
    let out = Command::new("dtc")
        .args(["-I", "dtb", "-O", "dts", dtb_path, "-o", &dts_path])
        .output()
        .map_err(|e| format!("dtc: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "dtc failed with status {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(dts_path)
}

fn collect_binding_paths(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            collect_binding_paths(&path, out);
        } else if ft.is_file()
            && matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("yaml" | "txt")
            )
        {
            out.push(path);
        }
    }
}

pub fn mainline_compatibles(linux_tree: &str) -> Result<HashSet<String>, String> {
    let root = Path::new(linux_tree)
        .join("Documentation")
        .join("devicetree")
        .join("bindings");
    if !root.is_dir() {
        return Err(format!("{}: not a Linux source tree", root.display()));
    }
    let mut paths = Vec::new();
    collect_binding_paths(&root, &mut paths);
    let out: HashSet<String> = paths
        .par_iter()
        .filter_map(|p| fs::read(p).ok())
        .flat_map_iter(|bytes| native::compat_tokens(&bytes))
        .collect();
    Ok(out)
}

pub fn compatibles_from_str(text: &str) -> Vec<Compat> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"compatible") {
            let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let mut j = i + "compatible".len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if prev_ok && j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                if let Some(semi_rel) = bytes[j..].iter().position(|&b| b == b';') {
                    let rhs = &bytes[j..j + semi_rel];
                    let mut k = 0;
                    while k < rhs.len() {
                        if rhs[k] == b'"' {
                            k += 1;
                            let start = k;
                            while k < rhs.len() && rhs[k] != b'"' {
                                k += 1;
                            }
                            if k < rhs.len() {
                                let s = String::from_utf8_lossy(&rhs[start..k]).into_owned();
                                *counts.entry(s).or_insert(0) += 1;
                                k += 1;
                            }
                        } else {
                            k += 1;
                        }
                    }
                    i = j + semi_rel + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    counts
        .into_iter()
        .map(|(string, count)| Compat { string, count })
        .collect()
}

pub fn compatibles(dts_path: &str) -> Vec<Compat> {
    let bytes = fs::read(dts_path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    compatibles_from_str(&text)
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut files: Vec<String> = Vec::new();
    let mut compat = false;
    let mut linux: Option<String> = None;
    let mut mods_dir: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--compat" => compat = true,
            "--linux" => {
                i += 1;
                linux = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with("--linux=") => {
                linux = Some(s["--linux=".len()..].to_owned());
            }
            "--mods" => {
                i += 1;
                mods_dir = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with("--mods=") => {
                mods_dir = Some(s["--mods=".len()..].to_owned());
            }
            _ if s.starts_with('-') => return None,
            _ => files.push(s.into_owned()),
        }
        i += 1;
    }
    if files.is_empty() {
        return None;
    }

    let bound = match linux {
        Some(ref tree) => match mainline_compatibles(tree) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("freya dts: {e}");
                return Some(ExitCode::from(1));
            }
        },
        None => None,
    };
    let drivers = mods_dir.as_deref().map(|d| mods::by_compat(&mods::scan(d)));

    for path in files {
        let dts_path = if path.ends_with(".dtb") {
            match decompile(&path) {
                Ok(out) => {
                    println!("{path} -> {out}");
                    out
                }
                Err(e) => {
                    eprintln!("freya dts: {e}");
                    return Some(ExitCode::from(1));
                }
            }
        } else {
            path
        };

        if compat || bound.is_some() || drivers.is_some() {
            let rows = compatibles(&dts_path);
            let width = rows.iter().map(|c| c.string.len()).max().unwrap_or(0);
            for c in &rows {
                let tag = match bound {
                    None => "",
                    Some(ref b) if b.contains(&c.string) => "bound  ",
                    Some(_) => "VENDOR ",
                };
                let ko = match drivers {
                    None => String::new(),
                    Some(ref d) => {
                        let list = d
                            .get(&c.string)
                            .map(|v| v.join(","))
                            .unwrap_or_else(|| "-".to_owned());
                        format!("  {list}")
                    }
                };
                let line = format!("  {tag}{:3}  {:<width$}{ko}", c.count, c.string);
                println!("{}", line.trim_end());
            }
            if let Some(ref b) = bound {
                let vendor = rows.iter().filter(|c| !b.contains(&c.string)).count();
                eprintln!(
                    "{vendor} of {} compatible(s) have no mainline binding",
                    rows.len()
                );
            }
        }
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_dts_compatibles() {
        let dts = r#"
/* comment with non-ASCII UTF-8: café résumé */
/ {
    compatible = "vendor,board", "mediatek,mt6789";
    node {
        compatible = "mediatek,mt6789";
    };
};
"#;
        let rows = compatibles_from_str(dts);
        assert_eq!(
            rows,
            vec![
                Compat {
                    string: "mediatek,mt6789".into(),
                    count: 2
                },
                Compat {
                    string: "vendor,board".into(),
                    count: 1
                },
            ]
        );
    }
}
