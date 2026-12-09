use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::Write;
use std::process::ExitCode;

use clap::ArgMatches;
use object::{Object, ObjectSymbol, SymbolKind};

#[derive(Debug, Clone)]
pub struct Symbol {
    pub addr: u64,
    pub name: String,
    pub kind: char,
}

#[derive(Debug, Clone)]
pub struct ConfigReport {
    pub version: String,
    pub toolchain: String,
    pub module_sig_forced: bool,
    pub ksyms_trimmed: bool,
    pub lto: &'static str,
    pub cfi: bool,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "kept for ConfigReport parity with Python unit")
    )]
    pub gki_hooks: bool,
    pub vendor_hooks_total: usize,
}

impl fmt::Display for ConfigReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lto = if self.lto != "none" {
            format!("LTO={}", self.lto)
        } else {
            "LTO=off".to_owned()
        };
        let cfi = if self.cfi { "CFI=on" } else { "CFI=off" };
        let sig = if self.module_sig_forced {
            "forced"
        } else {
            "off"
        };
        let trim = if self.ksyms_trimmed {
            "trimmed"
        } else {
            "full"
        };
        write!(
            f,
            "Linux {}  {}\n  {lto}  {cfi}  module-sig={sig}  exported-ksyms={trim}\n  vendor hooks (vh/rvh) compiled in {}",
            self.version, self.toolchain, self.vendor_hooks_total
        )
    }
}

pub fn symbols(elf_path: &str) -> Vec<Symbol> {
    let Ok(bytes) = fs::read(elf_path) else {
        return Vec::new();
    };
    let Ok(file) = object::File::parse(&*bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for sym in file.symbols() {
        let addr = sym.address();
        let Ok(name) = sym.name() else {
            continue;
        };
        if addr == 0 || name.is_empty() {
            continue;
        }
        let kind = match sym.kind() {
            SymbolKind::Text => 'T',
            SymbolKind::Data => 'D',
            _ => '?',
        };
        out.push(Symbol {
            addr,
            name: name.to_owned(),
            kind,
        });
    }
    out.sort_by_key(|s| s.addr);
    out
}

pub fn write_kallsyms(syms: &[Symbol], out_path: &str) -> Result<usize, std::io::Error> {
    let mut fh = fs::File::create(out_path)?;
    for s in syms {
        writeln!(fh, "{:016x} {} {}", s.addr, s.kind, s.name)?;
    }
    Ok(syms.len())
}

pub fn vendor_hooks(syms: &[Symbol]) -> Vec<String> {
    let seen: BTreeSet<&str> = syms
        .iter()
        .filter(|s| s.name.starts_with("trace_android_"))
        .map(|s| s.name.as_str())
        .collect();
    seen.into_iter().map(str::to_owned).collect()
}

pub fn config_from_bytes(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && let Some(rest) = k.strip_prefix("CONFIG_")
            && !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            out.insert(k.to_owned(), v.to_owned());
        }
    }
    out
}

fn parse_kernel_version(head: &str) -> Option<String> {
    let idx = head.find("Linux/")?;
    let after = &head[idx + "Linux/".len()..];
    let mut parts = after.split_whitespace();
    let _arch = parts.next()?;
    let ver = parts.next()?;
    let rest = parts.next()?;
    if rest.starts_with("Kernel") && ver.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        Some(ver.to_owned())
    } else {
        None
    }
}

pub fn report(ikconfig_path: &str, elf_path: Option<&str>) -> Result<ConfigReport, std::io::Error> {
    let bytes = fs::read(ikconfig_path)?;
    let cfg = config_from_bytes(&bytes);
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let version = parse_kernel_version(&head).unwrap_or_else(|| "unknown".to_owned());

    let lto = if cfg.get("CONFIG_LTO_CLANG_FULL").map(String::as_str) == Some("y") {
        "full"
    } else if cfg.get("CONFIG_LTO_CLANG_THIN").map(String::as_str) == Some("y") {
        "thin"
    } else {
        "none"
    };
    let cfi = cfg.get("CONFIG_CFI_CLANG").map(String::as_str) == Some("y");
    let module_sig_forced = cfg.get("CONFIG_MODULE_SIG_FORCE").map(String::as_str) == Some("y");
    let ksyms_trimmed = cfg.get("CONFIG_TRIM_UNUSED_KSYMS").map(String::as_str) == Some("y");
    let gki_hooks = cfg.contains_key("CONFIG_ANDROID_VENDOR_HOOKS")
        || cfg.keys().any(|k| k.starts_with("CONFIG_ANDROID_"));

    let hook_count = elf_path
        .map(|p| vendor_hooks(&symbols(p)).len())
        .unwrap_or(0);

    Ok(ConfigReport {
        version,
        toolchain: cfg
            .get("CONFIG_CC_VERSION_TEXT")
            .map(|s| s.trim_matches('"').to_owned())
            .unwrap_or_else(|| "unknown".to_owned()),
        module_sig_forced,
        ksyms_trimmed,
        lto,
        cfi,
        gki_hooks,
        vendor_hooks_total: hook_count,
    })
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut ikconfig: Option<String> = None;
    let mut elf: Option<String> = None;
    let mut hooks = false;
    let mut out_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--hooks" => hooks = true,
            "-o" | "--out" => {
                i += 1;
                out_path = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with("--out=") => {
                out_path = Some(s["--out=".len()..].to_owned());
            }
            _ if s.starts_with('-') => return None,
            _ => {
                if ikconfig.is_none() {
                    ikconfig = Some(s.into_owned());
                } else if elf.is_none() {
                    elf = Some(s.into_owned());
                } else {
                    return None;
                }
            }
        }
        i += 1;
    }
    let ikconfig = ikconfig?;

    let rpt = match report(&ikconfig, elf.as_deref()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("freya bringup: {ikconfig}: {e}");
            return Some(ExitCode::from(1));
        }
    };
    println!("{rpt}");
    if let Some(ref elf_path) = elf {
        let syms = symbols(elf_path);
        let out = out_path.unwrap_or_else(|| format!("{elf_path}.kallsyms"));
        match write_kallsyms(&syms, &out) {
            Ok(n) => {
                println!();
                println!("wrote {n} symbols -> {out} (use when /proc/kallsyms is stripped)");
            }
            Err(e) => {
                eprintln!("freya bringup: {out}: {e}");
                return Some(ExitCode::from(1));
            }
        }
        if hooks {
            let vh = vendor_hooks(&syms);
            println!();
            println!("vendor hook surface ({}):", vh.len());
            for h in vh {
                println!("  {h}");
            }
        }
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_parses_ikconfig_and_errors_on_missing() {
        let missing = report("/nonexistent_freya_ikconfig_file", None);
        assert!(missing.is_err());

        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("ikconfig");
        fs::write(
            &cfg,
            concat!(
                "# Linux/arm64 5.15.104 Kernel Configuration\n",
                "CONFIG_CC_VERSION_TEXT=\"Android (10087095) clang 17.0.2\"\n",
                "CONFIG_LTO_CLANG_THIN=y\n",
                "CONFIG_CFI_CLANG=y\n",
                "CONFIG_MODULE_SIG_FORCE=y\n",
                "CONFIG_TRIM_UNUSED_KSYMS=y\n",
                "CONFIG_ANDROID_VENDOR_HOOKS=y\n",
            ),
        )
        .unwrap();

        let rpt = report(cfg.to_str().unwrap(), None).unwrap();
        assert_eq!(rpt.version, "5.15.104");
        assert_eq!(rpt.lto, "thin");
        assert!(rpt.cfi);
        assert!(rpt.module_sig_forced);
        assert!(rpt.ksyms_trimmed);
        assert!(rpt.gki_hooks);
        assert!(rpt.toolchain.contains("clang 17.0.2"));
    }
}
