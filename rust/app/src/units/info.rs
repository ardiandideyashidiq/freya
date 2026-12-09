use std::collections::{BTreeMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;

const PROP_FILES: &[&str] = &["build.prop", "default.prop", "prop.default"];
pub const KEYS: &[&str] = &[
    "ro.product.vendor.brand",
    "ro.product.vendor.model",
    "ro.product.vendor.device",
    "ro.product.board",
    "ro.board.platform",
    "ro.soc.manufacturer",
    "ro.soc.model",
    "ro.build.version.release",
    "ro.build.version.sdk",
    "ro.build.version.security_patch",
    "ro.vendor.build.security_patch",
    "ro.product.first_api_level",
    "ro.board.api_level",
    "ro.board.first_api_level",
    "ro.vndk.version",
    "ro.build.display.id",
    "ro.vendor.build.fingerprint",
    "ro.treble.enabled",
    "ro.build.ab_update",
    "ro.virtual_ab.enabled",
    "ro.boot.dynamic_partitions",
];

pub fn props(path: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(bytes) = fs::read(path) else {
        return out;
    };
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && !k.starts_with('#')
        {
            out.insert(k.to_owned(), v.to_owned());
        }
    }
    out
}

fn walk_props(root: &Path, dir: &Path, out: &mut BTreeMap<String, BTreeMap<String, String>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            walk_props(root, &path, out);
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if PROP_FILES.contains(&name_str.as_ref()) {
            let rel = dir.strip_prefix(root).unwrap_or(dir);
            let part = rel
                .components()
                .next()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .unwrap_or_else(|| ".".to_owned());
            let map = out.entry(part).or_default();
            for (k, v) in props(&path) {
                map.insert(k, v);
            }
        }
    }
}

pub fn partitions(dump: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let root = Path::new(dump);
    walk_props(root, root, &mut out);
    out
}

pub fn table<'a>(
    parts: &'a BTreeMap<String, BTreeMap<String, String>>,
    keys: &[&'a str],
) -> Vec<(&'a str, Vec<(&'a str, &'a str)>)> {
    let mut rows = Vec::new();
    for &k in keys {
        let vals: Vec<(&str, &str)> = parts
            .iter()
            .filter_map(|(p, m)| m.get(k).map(|v| (p.as_str(), v.as_str())))
            .collect();
        if !vals.is_empty() {
            rows.push((k, vals));
        }
    }
    rows
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_INFO").as_deref() == Some(OsStr::new("original")) {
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
    if args.len() != 1 {
        return None;
    }
    let dump = args[0].to_string_lossy();
    if dump.starts_with('-') {
        return None;
    }

    let parts = partitions(&dump);
    for (key, vals) in table(&parts, KEYS) {
        let unique: HashSet<&str> = vals.iter().map(|&(_, v)| v).collect();
        if unique.len() == 1 {
            let v = vals[0].1;
            let pnames: Vec<&str> = vals.iter().map(|&(p, _)| p).collect();
            println!("{key} = {v}  [{}]", pnames.join(" "));
            continue;
        }
        println!("{key}");
        for (part, val) in vals {
            println!("    {part:<12} {val}");
        }
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_groups_per_partition() {
        let mut parts = BTreeMap::new();
        let mut sys = BTreeMap::new();
        sys.insert("ro.build.version.sdk".into(), "33".into());
        sys.insert("ro.vndk.version".into(), "31".into());
        let mut ven = BTreeMap::new();
        ven.insert("ro.build.version.sdk".into(), "31".into());
        ven.insert("ro.vndk.version".into(), "31".into());
        parts.insert("system".into(), sys);
        parts.insert("vendor".into(), ven);

        let rows = table(&parts, KEYS);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "ro.build.version.sdk");
        assert_eq!(rows[1].0, "ro.vndk.version");
    }
}
