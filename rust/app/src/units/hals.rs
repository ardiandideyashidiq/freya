use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::ArgMatches;
use quick_xml::Reader;
use quick_xml::events::Event;

const RC_DIRS: &[&str] = &["vendor/etc/init", "odm/etc/init", "vendor/odm/etc/init"];

#[derive(Debug, Clone)]
pub struct Hal {
    pub fmt: String,
    pub name: String,
    pub versions: Vec<String>,
    pub instances: Vec<String>,
    pub source: String,
}

impl fmt::Display for Hal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ver = self.versions.join(",");
        let sep = if self.fmt == "hidl" {
            "@"
        } else if !ver.is_empty() {
            " v"
        } else {
            ""
        };
        write!(
            f,
            "{:<5} {}{sep}{ver}  {}",
            self.fmt,
            self.name,
            self.instances.join(" ")
        )
    }
}

#[derive(Debug, Clone)]
pub struct Service {
    #[allow(dead_code)]
    pub name: String,
    pub binary: String,
    pub interfaces: Vec<String>,
    pub source: String,
}

fn dedup_push(vec: &mut Vec<String>, item: String) {
    if !vec.contains(&item) {
        vec.push(item);
    }
}

fn push_if_file(out: &mut Vec<PathBuf>, p: PathBuf) {
    if p.is_file() {
        out.push(p);
    }
}

fn manifest_paths(dump: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();

    push_if_file(&mut out, dump.join("vendor/etc/vintf/manifest.xml"));
    for sub in ["vendor/etc/vintf/manifest", "odm/etc/vintf/manifest"] {
        let dir = dump.join(sub);
        if let Ok(rd) = fs::read_dir(&dir) {
            let mut files: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("xml"))
                .collect();
            files.sort();
            out.extend(files);
        }
    }
    push_if_file(&mut out, dump.join("odm/etc/vintf/manifest.xml"));
    push_if_file(&mut out, dump.join("vendor/manifest.xml"));
    let odm_etc = dump.join("odm/etc");
    if let Ok(rd) = fs::read_dir(&odm_etc) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("manifest") && n.ends_with(".xml"))
            })
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

pub fn parse_manifest_xml(xml: &str, rel: &str) -> Option<Vec<Hal>> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();

    let mut in_hal = false;
    let mut in_interface = false;
    let mut current_tag: Option<String> = None;

    let mut fmt = String::from("hidl");
    let mut hal_name: Option<String> = None;
    let mut versions: Vec<String> = Vec::new();
    let mut instances: Vec<String> = Vec::new();
    let mut iface_name: Option<String> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if tag == "hal" {
                    in_hal = true;
                    in_interface = false;
                    fmt = String::from("hidl");
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"format" {
                            fmt = String::from_utf8_lossy(&attr.value).into_owned();
                        }
                    }
                    hal_name = None;
                    versions.clear();
                    instances.clear();
                } else if in_hal && tag == "interface" {
                    in_interface = true;
                    iface_name = None;
                } else if in_hal {
                    current_tag = Some(tag);
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if tag == "hal" && in_hal {
                    out.push(Hal {
                        fmt: fmt.clone(),
                        name: hal_name.take().unwrap_or_else(|| "?".to_owned()),
                        versions: std::mem::take(&mut versions),
                        instances: std::mem::take(&mut instances),
                        source: rel.to_owned(),
                    });
                    in_hal = false;
                } else if tag == "interface" && in_interface {
                    in_interface = false;
                    iface_name = None;
                }
                current_tag = None;
            }
            Ok(Event::Text(e)) => {
                if !in_hal {
                    continue;
                }
                let text = e.unescape().ok()?.into_owned();
                match current_tag.as_deref() {
                    Some("name") => {
                        if in_interface {
                            iface_name = Some(text);
                        } else if hal_name.is_none() {
                            hal_name = Some(text);
                        }
                    }
                    Some("instance") if in_interface => {
                        if let Some(ref iname) = iface_name {
                            dedup_push(&mut instances, format!("{iname}/{text}"));
                        }
                    }
                    Some("version") => {
                        dedup_push(&mut versions, text);
                    }
                    Some("fqname") => {
                        let fq = text.trim();
                        if let Some((_, rhs)) = fq.rsplit_once("::") {
                            dedup_push(&mut instances, rhs.to_owned());
                        } else {
                            dedup_push(&mut instances, fq.to_owned());
                        }
                        if let Some(rest) = fq.strip_prefix('@')
                            && let Some((ver, _)) = rest.split_once("::")
                        {
                            dedup_push(&mut versions, ver.to_owned());
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }
    Some(out)
}

pub fn manifests(dump: &str) -> Vec<Hal> {
    let dump_path = Path::new(dump);
    let mut out = Vec::new();
    for path in manifest_paths(dump_path) {
        let rel = path
            .strip_prefix(dump_path)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(hals) = parse_manifest_xml(&text, &rel) {
            out.extend(hals);
        }
    }
    out
}

pub fn parse_rc(text: &str, rel: &str) -> Vec<Service> {
    let mut out: Vec<Service> = Vec::new();
    let mut active = false;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() || words[0].starts_with('#') {
            continue;
        }
        if words[0] == "service" && words.len() >= 3 {
            out.push(Service {
                name: words[1].to_owned(),
                binary: words[2].to_owned(),
                interfaces: Vec::new(),
                source: rel.to_owned(),
            });
            active = true;
        } else if matches!(words[0], "on" | "import") {
            active = false;
        } else if words[0] == "interface"
            && active
            && words.len() >= 3
            && let Some(cur) = out.last_mut()
        {
            cur.interfaces.push(format!("{}/{}", words[1], words[2]));
        }
    }
    out
}

pub fn services(dump: &str) -> Vec<Service> {
    let dump_path = Path::new(dump);
    let mut out = Vec::new();
    for d in RC_DIRS {
        let dir = dump_path.join(d);
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rc"))
            .collect();
        files.sort();
        for path in files {
            let rel = path
                .strip_prefix(dump_path)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            out.extend(parse_rc(&text, &rel));
        }
    }
    out
}

fn file_stem(p: &str) -> &str {
    Path::new(p)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

fn base_name(p: &str) -> &str {
    Path::new(p)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

pub fn serving<'a>(hal: &Hal, svcs: &'a [Service]) -> (Vec<&'a Service>, bool) {
    let mut hits: Vec<&Service> = svcs
        .iter()
        .filter(|s| {
            s.interfaces.iter().any(|i| {
                let left = i.split('@').next().unwrap_or("");
                let pkg = left.split("::").next().unwrap_or("");
                pkg == hal.name
            })
        })
        .collect();

    if hits.is_empty() && !hal.source.ends_with("/manifest.xml") {
        let stem = file_stem(&hal.source);
        hits = svcs
            .iter()
            .filter(|s| file_stem(&s.source) == stem)
            .collect();
    }
    if !hits.is_empty() {
        return (hits, true);
    }
    let guess: Vec<&Service> = svcs
        .iter()
        .filter(|s| {
            let b = base_name(&s.binary);
            b.starts_with(&format!("{}@", hal.name))
                || b.starts_with(&format!("{}.service", hal.name))
                || b.starts_with(&format!("{}-service", hal.name))
        })
        .collect();
    (guess, false)
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_HALS").as_deref() == Some(OsStr::new("original")) {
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

    let svcs = services(&dump);
    for h in manifests(&dump) {
        let (served, exact) = serving(&h, &svcs);
        let mark = if served.is_empty() {
            " "
        } else if exact {
            "="
        } else {
            "~"
        };
        let bins_set: BTreeSet<&str> = served.iter().map(|s| s.binary.as_str()).collect();
        let bins = if bins_set.is_empty() {
            "-".to_owned()
        } else {
            bins_set.into_iter().collect::<Vec<_>>().join(" ")
        };
        println!("{mark} {h}");
        println!("      {bins}");
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_and_rc_match() {
        let xml = r#"
<manifest version="1.0" type="device">
  <hal format="hidl">
    <name>android.hardware.vibrator</name>
    <version>1.0</version>
    <interface><name>IVibrator</name><instance>default</instance></interface>
  </hal>
</manifest>
"#;
        let hals = parse_manifest_xml(xml, "vendor/etc/vintf/manifest.xml").unwrap();
        assert_eq!(hals.len(), 1);
        let rc = "service vendor.vibrator-1-0 /vendor/bin/hw/android.hardware.vibrator@1.0-service\n    interface android.hardware.vibrator@1.0::IVibrator default\n";
        let svcs = parse_rc(rc, "vendor/etc/init/vibrator.rc");
        let (hits, exact) = serving(&hals[0], &svcs);
        assert!(exact);
        assert_eq!(hits.len(), 1);
    }
}
