//! Plaintext sniffing (`freya/verify.py`).

use super::native;

const MAGICS: &[(&[u8], &str)] = &[
    (b"<?xml", "xml"),
    (b"\x89PNG\r\n\x1a\n", "png"),
    (b"\xff\xd8\xff", "jpeg"),
    (b"PK\x03\x04", "zip"),
    (b"\x1f\x8b", "gzip"),
    (b"\x28\xb5\x2f\xfd", "zstd"),
    (b"\x7fELF", "elf"),
    (b"dex\n", "dex"),
];

/// Best-effort format name for a plaintext buffer, else `None`.
#[allow(dead_code)]
pub fn sniff(buf: &[u8]) -> Option<&'static str> {
    if buf.is_empty() {
        return None;
    }
    for (magic, name) in MAGICS {
        if buf.starts_with(magic) {
            return Some(name);
        }
    }

    let head = &buf[..buf.len().min(256)];
    let trimmed = trim_ascii_start(head);
    if let Some(&first) = trimmed.first()
        && matches!(first, b'<' | b'{' | b'[')
        && native::printable_ratio(&buf[..buf.len().min(4096)]) > 0.9
    {
        return Some(if first == b'<' { "xml" } else { "json" });
    }

    if looks_mnn(buf) {
        return Some("mnn-model");
    }

    let sample = &buf[..buf.len().min(4096)];
    if native::printable_ratio(sample) > 0.95 && native::entropy(sample) < 6.0 {
        return Some("text");
    }
    None
}

#[allow(dead_code)]
fn trim_ascii_start(mut s: &[u8]) -> &[u8] {
    while let Some((&b, rest)) = s.split_first() {
        if b.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    s
}

#[allow(dead_code)]
fn looks_mnn(buf: &[u8]) -> bool {
    if buf.len() < 64 {
        return false;
    }
    let root = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if !(0 < root && root < buf.len()) {
        return false;
    }
    native::printable_ratio(&buf[0x40..buf.len().min(0x60)]) > 0.8
}
