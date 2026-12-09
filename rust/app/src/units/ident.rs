use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::process::ExitCode;

use clap::ArgMatches;

use crate::core::native;

const MAGIC: &[(usize, &[u8], &str)] = &[
    (0, b"\x7fELF", "elf"),
    (0, b"PK\x03\x04", "zip/apk/jar"),
    (0, b"dex\n", "dex"),
    (0, b"\x89PNG\r\n\x1a\n", "png"),
    (0, b"\xff\xd8\xff", "jpeg"),
    (0, b"RIFF", "riff"),
    (0, b"\x1f\x8b", "gzip"),
    (0, b"BZh", "bzip2"),
    (0, b"\xfd7zXZ\x00", "xz"),
    (0, b"\x28\xb5\x2f\xfd", "zstd"),
    (0, b"\x04\x22\x4d\x18", "lz4"),
    (0, b"ANDROID!", "android-boot"),
    (0, b"<?xml", "xml"),
    (0, b"<", "xml?"),
    (0, b"{", "json?"),
    (0, b"AVB0", "avb-vbmeta"),
    (0, b"AVBf", "avb-footer"),
    (0, b"\xd0\x0d\xfe\xed", "dtb"),
    (0, b"MNN", "mnn-model"),
    (0, b"OBTl", "tflite?"),
    (0, b"\x00asm", "wasm"),
];

pub const ENCRYPTED: &str = "encrypted?";

#[derive(Debug, Clone)]
pub struct Ident {
    pub label: &'static str,
    pub entropy: f64,
    pub size: usize,
    pub printable: f64,
    pub note: &'static str,
}

impl Ident {
    pub fn likely_encrypted(&self) -> bool {
        if self.label == ENCRYPTED || self.label.starts_with("transsion-") {
            return true;
        }
        self.entropy >= 7.8 && self.printable < 0.35 && self.label == "unknown"
    }
}

fn is_flatbuffer_mnn(buf: &[u8]) -> bool {
    if buf.len() < 64 {
        return false;
    }
    let root = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if !(0 < root && root < buf.len()) {
        return false;
    }
    let window = &buf[0x40..buf.len().min(0x60)];
    native::printable_ratio(window) > 0.8
}

pub fn classify(buf: &[u8], name: &str) -> Ident {
    let size = buf.len();
    let ent = if size > 0 {
        native::entropy(&buf[..size.min(65536)])
    } else {
        0.0
    };
    let pr = if size > 0 {
        native::printable_ratio(&buf[..size.min(4096)])
    } else {
        0.0
    };

    let low = name.to_ascii_lowercase();
    if low.ends_with(".xenc") {
        return Ident {
            label: "transsion-xenc",
            entropy: ent,
            size,
            printable: pr,
            note: "lucid/PowerXtend encrypted XML (AES, see hunt)",
        };
    }
    if low.ends_with("_encry.mnn") || low.ends_with(".emnn") {
        return Ident {
            label: "transsion-encry-mnn",
            entropy: ent,
            size,
            printable: pr,
            note: "encrypted MNN; 0x30-byte header then ciphertext",
        };
    }

    for &(off, sig, label) in MAGIC {
        if buf.len() >= off + sig.len() && &buf[off..off + sig.len()] == sig {
            if label == "mnn-model" || (label.ends_with('?') && ent >= 7.8) {
                continue;
            }
            return Ident {
                label,
                entropy: ent,
                size,
                printable: pr,
                note: "",
            };
        }
    }

    if is_flatbuffer_mnn(buf) {
        return Ident {
            label: "mnn-model",
            entropy: ent,
            size,
            printable: pr,
            note: "flatbuffer, no ascii magic",
        };
    }

    let label = if ent >= 7.8 && pr < 0.35 {
        ENCRYPTED
    } else {
        "unknown"
    };
    Ident {
        label,
        entropy: ent,
        size,
        printable: pr,
        note: "",
    }
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_IDENT").as_deref() == Some(OsStr::new("original")) {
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
    if args.is_empty() {
        return None;
    }

    let mut files = Vec::new();
    for a in args {
        let s = a.to_string_lossy();
        if s.starts_with('-') {
            return None;
        }
        files.push(s.into_owned());
    }

    for path in files {
        let fh = match File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("freya ident: {path}: {e}");
                return Some(ExitCode::from(1));
            }
        };
        let mut buf = Vec::with_capacity(1 << 16);
        if let Err(e) = fh.take(1 << 16).read_to_end(&mut buf) {
            eprintln!("freya ident: {path}: {e}");
            return Some(ExitCode::from(1));
        }
        let info = classify(&buf, &path);
        let tag = if info.likely_encrypted() {
            "encrypted"
        } else {
            "plain"
        };
        let note_suffix = if info.note.is_empty() {
            String::new()
        } else {
            format!(" :: {}", info.note)
        };
        println!(
            "{path}: {} ({tag}) entropy={:.2} size={}{note_suffix}",
            info.label, info.entropy, info.size
        );
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_plain_xml() {
        let res = classify(b"<?xml version=\"1.0\"?><root/>", "foo.xml");
        assert_eq!(res.label, "xml");
        assert!(!res.likely_encrypted());
    }

    #[test]
    fn detects_vendor_extensions() {
        let xenc = classify(b"\x00\x01\x02", "config.xenc");
        assert_eq!(xenc.label, "transsion-xenc");
        assert!(xenc.likely_encrypted());

        let mnn = classify(b"\x00\x01\x02", "model_encry.mnn");
        assert_eq!(mnn.label, "transsion-encry-mnn");
        assert!(mnn.likely_encrypted());
    }
}
