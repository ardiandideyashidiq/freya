use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;

use crate::core::native;

use super::hals;

const VENDOR_LIBS: &[&str] = &[
    "vendor/lib64",
    "vendor/lib64/hw",
    "vendor/lib64/egl",
    "odm/lib64",
    "vendor/lib",
    "vendor/lib/hw",
    "vendor/lib/egl",
    "odm/lib",
];
const SYSTEM_LIBS: &[&str] = &[
    "system/lib64",
    "system/lib",
    "system/system/lib64",
    "system/system/lib",
    "system_ext/lib64",
    "system_ext/lib",
];

#[derive(Debug, Default)]
pub struct Closure {
    pub blobs: Vec<String>,
    pub system: BTreeSet<String>,
    pub missing: BTreeMap<String, String>,
}

pub fn needed(path: &Path) -> (bool, Vec<String>) {
    let Ok(buf) = fs::read(path) else {
        return (false, Vec::new());
    };
    (buf.get(4) == Some(&2), native::elf_needed(&buf))
}

pub struct Index {
    pub vendor32: HashMap<String, String>,
    pub vendor64: HashMap<String, String>,
    pub system32: HashSet<String>,
    pub system64: HashSet<String>,
}

fn ls_so(dump: &Path, dir: &str) -> Vec<String> {
    let full = dump.join(dir);
    let Ok(rd) = fs::read_dir(full) else {
        return Vec::new();
    };
    rd.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".so") {
                Some(name)
            } else {
                None
            }
        })
        .collect()
}

impl Index {
    pub fn new(dump: &str) -> Self {
        let dump_path = Path::new(dump);
        let mut idx = Self {
            vendor32: HashMap::new(),
            vendor64: HashMap::new(),
            system32: HashSet::new(),
            system64: HashSet::new(),
        };
        for d in VENDOR_LIBS {
            let is64 = d.contains("lib64");
            for name in ls_so(dump_path, d) {
                let map = if is64 {
                    &mut idx.vendor64
                } else {
                    &mut idx.vendor32
                };
                map.entry(name.clone())
                    .or_insert_with(|| format!("{d}/{name}"));
            }
        }
        for d in SYSTEM_LIBS {
            let is64 = d.contains("lib64");
            let set = if is64 {
                &mut idx.system64
            } else {
                &mut idx.system32
            };
            for name in ls_so(dump_path, d) {
                set.insert(name);
            }
        }
        idx
    }
}

pub fn closure(dump: &str, roots: &[String], index: Option<&Index>) -> Closure {
    let owned_idx;
    let idx = match index {
        Some(i) => i,
        None => {
            owned_idx = Index::new(dump);
            &owned_idx
        }
    };
    let mut out = Closure::default();
    let mut todo = VecDeque::new();
    let mut seen = HashSet::new();
    for r in roots {
        if seen.insert(r.clone()) {
            todo.push_back(r.clone());
        }
    }
    let dump_path = Path::new(dump);
    while let Some(rel) = todo.pop_front() {
        out.blobs.push(rel.clone());
        let (is64, libs) = needed(&dump_path.join(&rel));
        let (vendor, system) = if is64 {
            (&idx.vendor64, &idx.system64)
        } else {
            (&idx.vendor32, &idx.system32)
        };
        for lib in libs {
            if let Some(dep) = vendor.get(&lib) {
                if seen.insert(dep.clone()) {
                    todo.push_back(dep.clone());
                }
            } else if system.contains(&lib) {
                out.system.insert(lib);
            } else {
                out.missing.entry(lib).or_insert_with(|| rel.clone());
            }
        }
    }
    out
}

type Group = (String, Vec<String>, Vec<String>);
type SectionsOut = (Vec<(String, Vec<String>)>, Vec<String>, Closure);

pub fn sections(dump: &str, groups: &[Group]) -> SectionsOut {
    let idx = Index::new(dump);
    let mut total = Closure::default();
    let mut per: Vec<(String, HashSet<String>, Vec<String>)> = Vec::new();
    for (title, roots, extra) in groups {
        let c = closure(dump, roots, Some(&idx));
        total.system.extend(c.system);
        for (lib, user) in c.missing {
            total.missing.entry(lib).or_insert(user);
        }
        let mut files = c.blobs;
        files.extend(extra.iter().cloned());
        per.push((title.clone(), roots.iter().cloned().collect(), files));
    }

    let mut users: HashMap<String, usize> = HashMap::new();
    for (_, _, files) in &per {
        let unique: HashSet<&str> = files.iter().map(String::as_str).collect();
        for f in unique {
            *users.entry(f.to_owned()).or_insert(0) += 1;
        }
    }
    let all_roots: HashSet<&str> = per
        .iter()
        .flat_map(|(_, r, _)| r.iter().map(String::as_str))
        .collect();
    let mut shared: Vec<String> = users
        .into_iter()
        .filter(|(f, n)| *n > 1 && !all_roots.contains(f.as_str()))
        .map(|(f, _)| f)
        .collect();
    shared.sort();

    let mut seen: HashSet<String> = shared.iter().cloned().collect();
    let mut out = Vec::new();
    for (title, _, files) in per {
        let mut mine = Vec::new();
        for f in files {
            if seen.insert(f.clone()) {
                mine.push(f);
            }
        }
        if !mine.is_empty() {
            out.push((title, mine));
        }
    }
    total.blobs = out
        .iter()
        .flat_map(|(_, fs)| fs.iter().cloned())
        .chain(shared.iter().cloned())
        .collect();
    (out, shared, total)
}

fn hal_groups(dump: &str) -> (Vec<Group>, Vec<String>) {
    let svcs = hals::services(dump);
    struct Entry {
        names: Vec<String>,
        exact: bool,
        extra: Vec<String>,
    }
    let mut groups: BTreeMap<Vec<String>, Entry> = BTreeMap::new();
    let mut unserved = Vec::new();

    for h in hals::manifests(dump) {
        let (served, exact) = hals::serving(&h, &svcs);
        if served.is_empty() {
            unserved.push(h.name);
            continue;
        }
        let mut key_set: BTreeSet<String> = served
            .iter()
            .map(|s| s.binary.trim_start_matches('/').to_owned())
            .collect();
        let key: Vec<String> = key_set.iter().cloned().collect();
        let entry = groups.entry(key).or_insert_with(|| Entry {
            names: Vec::new(),
            exact: true,
            extra: Vec::new(),
        });
        if !entry.names.contains(&h.name) {
            entry.names.push(h.name.clone());
        }
        entry.exact &= exact;
        for s in &served {
            entry.extra.push(s.source.clone());
        }
        if !h.source.ends_with("/manifest.xml") {
            entry.extra.push(h.source.clone());
        }
        key_set.clear();
    }

    let mut items: Vec<(Vec<String>, Entry)> = groups.into_iter().collect();
    items.sort_by(|a, b| a.1.names[0].cmp(&b.1.names[0]));

    let out = items
        .into_iter()
        .map(|(key, g)| {
            let suffix = if g.exact { "" } else { "  (guess)" };
            let title = format!("{}{suffix}", g.names.join(", "));
            let mut dedup_extra = Vec::new();
            for e in g.extra {
                if !dedup_extra.contains(&e) {
                    dedup_extra.push(e);
                }
            }
            (title, key, dedup_extra)
        })
        .collect();
    (out, unserved)
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_BLOBS").as_deref() == Some(OsStr::new("original")) {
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

    let mut dump: Option<String> = None;
    let mut roots: Vec<String> = Vec::new();
    let mut hal: Option<String> = None;
    let mut all = false;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--all" => all = true,
            "--hal" => {
                i += 1;
                hal = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with("--hal=") => {
                hal = Some(s["--hal=".len()..].to_owned());
            }
            _ if s.starts_with('-') => return None,
            _ => {
                if dump.is_none() {
                    dump = Some(s.into_owned());
                } else {
                    roots.push(s.into_owned());
                }
            }
        }
        i += 1;
    }
    let dump = dump?;

    if all {
        let (groups, unserved) = hal_groups(&dump);
        let (secs, shared, c) = sections(&dump, &groups);
        for (title, files) in &secs {
            println!("# {title}");
            for f in files {
                println!("{f}");
            }
            println!();
        }
        if !shared.is_empty() {
            println!("# shared");
            for f in &shared {
                println!("{f}");
            }
        }
        eprintln!(
            "{} HAL group(s), {} vendor file(s), {} shared, {} lib(s) from system",
            secs.len(),
            c.blobs.len(),
            shared.len(),
            c.system.len()
        );
        for name in unserved {
            eprintln!("no binary found for {name}");
        }
        for (lib, user) in &c.missing {
            eprintln!("missing {lib}  (needed by {user})");
        }
        return Some(ExitCode::SUCCESS);
    }

    if let Some(ref hal_filter) = hal {
        let svcs = hals::services(&dump);
        for h in hals::manifests(&dump) {
            if h.name.contains(hal_filter.as_str()) {
                for s in hals::serving(&h, &svcs).0 {
                    roots.push(s.binary.trim_start_matches('/').to_owned());
                }
            }
        }
    }
    if roots.is_empty() {
        eprintln!("nothing to resolve: give dump-relative ELF paths or --hal");
        return Some(ExitCode::from(2));
    }

    let c = closure(&dump, &roots, None);
    for rel in &c.blobs {
        println!("{rel}");
    }
    eprintln!(
        "{} vendor file(s), {} lib(s) from system",
        c.blobs.len(),
        c.system.len()
    );
    for (lib, user) in &c.missing {
        eprintln!("missing {lib}  (needed by {user})");
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_libs_moved_to_shared_once() {
        let tmp = std::env::temp_dir().join("freya_test_blobs");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("vendor/bin")).unwrap();
        let groups = vec![
            (
                "g1".to_owned(),
                vec!["vendor/bin/a".to_owned()],
                vec!["vendor/lib64/shared.so".to_owned()],
            ),
            (
                "g2".to_owned(),
                vec!["vendor/bin/b".to_owned()],
                vec!["vendor/lib64/shared.so".to_owned()],
            ),
        ];
        let (secs, shared, _) = sections(tmp.to_str().unwrap(), &groups);
        assert_eq!(shared, vec!["vendor/lib64/shared.so"]);
        assert_eq!(secs.len(), 2);
        let _ = fs::remove_dir_all(&tmp);
    }
}
