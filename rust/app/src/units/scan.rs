use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use rayon::prelude::*;
use serde::Serialize;

use super::ident;

const SNIFF_LEN: u64 = 1 << 16;
const SKIP_DIRS: &[&str] = &[".git", "cacerts"];
const SKIP_EXT: &[&str] = &[
    "apk", "jar", "odex", "vdex", "art", "ttf", "otf", "png", "jpg", "webp", "mp3", "mp4", "ogg",
];

#[derive(Debug, Clone, Serialize)]
pub struct Record {
    pub path: String,
    pub label: &'static str,
    pub size: u64,
    pub entropy: f64,
    pub encrypted: bool,
    pub note: &'static str,
}

fn walk_files(
    root: &Path,
    dir: &Path,
    min_size: u64,
    out: &mut Vec<(std::path::PathBuf, String, u64)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if ft.is_dir() {
            if !SKIP_DIRS.contains(&name_str.as_ref()) {
                walk_files(root, &path, min_size, out);
            }
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        if size < min_size {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if SKIP_EXT.contains(&ext.as_str()) && !(name_str.ends_with("_encry.mnn") || ext == "xenc")
        {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        out.push((path, rel, size));
    }
}

pub fn scan(root: &str, min_size: u64) -> Vec<Record> {
    let root_path = Path::new(root);
    let mut todo = Vec::new();
    walk_files(root_path, root_path, min_size, &mut todo);

    todo.into_par_iter()
        .map_init(
            || Vec::with_capacity(SNIFF_LEN as usize),
            |head, (full, rel, size)| {
                let fh = File::open(&full).ok()?;
                head.clear();
                fh.take(SNIFF_LEN).read_to_end(head).ok()?;
                let info = ident::classify(head, &rel);
                let entropy = (info.entropy * 1000.0).round() / 1000.0;
                let encrypted = info.likely_encrypted() || info.label.starts_with("transsion");
                Some(Record {
                    path: rel,
                    label: info.label,
                    size,
                    entropy,
                    encrypted,
                    note: info.note,
                })
            },
        )
        .flatten()
        .collect()
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut dump: Option<String> = None;
    let mut min_size: u64 = 64;
    let mut encrypted_only = false;
    let mut json_out = false;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--encrypted-only" => encrypted_only = true,
            "--json" => json_out = true,
            "--min-size" => {
                i += 1;
                let val = args.get(i)?.to_string_lossy();
                min_size = val.parse().ok()?;
            }
            _ if s.starts_with("--min-size=") => {
                let val = &s["--min-size=".len()..];
                min_size = val.parse().ok()?;
            }
            _ if s.starts_with('-') => return None,
            _ => {
                if dump.is_some() {
                    return None;
                }
                dump = Some(s.into_owned());
            }
        }
        i += 1;
    }
    let dump = dump?;

    let mut records = scan(&dump, min_size);
    let total_files = records.len();
    let enc_count = records.iter().filter(|r| r.encrypted).count();
    let libs_count = records.iter().filter(|r| r.label == "elf").count();

    if json_out {
        let selected: Vec<&Record> = if encrypted_only {
            records.iter().filter(|r| r.encrypted).collect()
        } else {
            records.iter().collect()
        };
        if let Ok(text) = serde_json::to_string_pretty(&selected) {
            println!("{text}");
        }
        return Some(ExitCode::SUCCESS);
    }

    if encrypted_only {
        records.retain(|r| r.encrypted);
    }
    records.sort_by(|a, b| {
        (!a.encrypted).cmp(&!b.encrypted).then_with(|| {
            b.entropy
                .partial_cmp(&a.entropy)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    let mut out = BufWriter::new(io::stdout().lock());
    for r in &records {
        let flag = if r.encrypted { "ENC" } else { "   " };
        let note_suffix = if r.note.is_empty() {
            String::new()
        } else {
            format!("  # {}", r.note)
        };
        let _ = writeln!(
            out,
            "{flag} {:5.2} {:>12} {:<20} {}{note_suffix}",
            r.entropy, r.size, r.label, r.path
        );
    }
    let _ = out.flush();
    eprintln!();
    eprintln!(
        "{enc_count} encrypted candidate(s), {total_files} file(s), {libs_count} ELF(s). Run `freya hunt` on the vendor libraries."
    );
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_respects_skips_overrides_and_min_size() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::write(root.join(".git/HEAD"), vec![b'A'; 128]).unwrap();
        fs::write(root.join("icon.png"), vec![0x89; 128]).unwrap();
        fs::write(root.join("tiny.bin"), vec![0x41; 16]).unwrap();
        fs::write(root.join("cfg.xenc"), vec![0x11; 128]).unwrap();
        fs::write(root.join("m_encry.mnn"), vec![0x22; 128]).unwrap();

        let recs = scan(root.to_str().unwrap(), 64);
        let paths: Vec<&str> = recs.iter().map(|r| r.path.as_str()).collect();
        assert!(!paths.iter().any(|p| p.contains(".git")));
        assert!(!paths.contains(&"icon.png"));
        assert!(!paths.contains(&"tiny.bin"));
        assert!(paths.contains(&"cfg.xenc"));
        assert!(paths.contains(&"m_encry.mnn"));
        assert!(recs.iter().all(|r| r.encrypted));
    }
}
