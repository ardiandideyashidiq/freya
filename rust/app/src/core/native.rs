//! Pure-Rust equivalents of `freya/native.py` and `native/*.c`.

/// Shannon entropy in bits/byte (0.0..=8.0).
pub fn entropy(buf: &[u8]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in buf {
        counts[b as usize] += 1;
    }
    let n = buf.len() as f64;
    let mut h = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = (c as f64) / n;
            h -= p * p.log2();
        }
    }
    h
}

/// Fraction of bytes that are printable ASCII (incl. tab, LF, CR).
pub fn printable_ratio(buf: &[u8]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let ok = buf
        .iter()
        .filter(|&&b| matches!(b, 9 | 10 | 13 | 0x20..=0x7E))
        .count();
    (ok as f64) / (buf.len() as f64)
}

/// XOR `buf` with a repeating `key`.
#[allow(dead_code)]
pub fn xor(buf: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return buf.to_vec();
    }
    let klen = key.len();
    buf.iter()
        .enumerate()
        .map(|(i, &b)| b ^ key[i % klen])
        .collect()
}

/// Offset of `needle` in `hay`.
#[allow(dead_code)]
pub fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Best single-byte XOR key by printable ratio -> `(key, score)`.
#[allow(dead_code)]
pub fn xor1_guess(buf: &[u8]) -> (u8, f64) {
    if buf.is_empty() {
        return (0, 0.0);
    }
    let mut counts = [0u64; 256];
    for &b in buf {
        counts[b as usize] += 1;
    }
    let n = buf.len() as f64;
    let mut best_k = 0u8;
    let mut best_r = -1.0f64;
    for k in 0u8..=255 {
        let mut pr = 0u64;
        for (b, &c) in counts.iter().enumerate() {
            if c > 0 {
                let x = (b as u8) ^ k;
                if matches!(x, 9 | 10 | 13 | 0x20..=0x7E) {
                    pr += c;
                }
            }
        }
        let r = (pr as f64) / n;
        if r > best_r {
            best_r = r;
            best_k = k;
        }
    }
    (best_k, best_r)
}

/// `(offset, length)` of every run of at least `min_len` bytes in `0x20..=0x7e`.
#[allow(dead_code)]
pub fn strings(buf: &[u8], min_len: usize) -> Vec<(usize, usize)> {
    let min_len = min_len.max(1);
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &b) in buf.iter().enumerate() {
        if (0x20..=0x7E).contains(&b) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            let len = i - s;
            if len >= min_len {
                out.push((s, len));
            }
        }
    }
    if let Some(s) = start {
        let len = buf.len() - s;
        if len >= min_len {
            out.push((s, len));
        }
    }
    out
}

/// Every `vendor,name` token matching `[a-z0-9][a-z0-9-]*,[a-z0-9][a-z0-9.+_-]*`.
#[allow(dead_code)]
pub fn compat_tokens(buf: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let n = buf.len();
    let mut i = 0;
    while i < n {
        if is_alnum_lower(buf[i]) {
            let start = i;
            i += 1;
            while i < n && (is_alnum_lower(buf[i]) || buf[i] == b'-') {
                i += 1;
            }
            if i < n && buf[i] == b',' && i + 1 < n && is_alnum_lower(buf[i + 1]) {
                i += 2;
                while i < n
                    && (is_alnum_lower(buf[i]) || matches!(buf[i], b'.' | b'+' | b'_' | b'-'))
                {
                    i += 1;
                }
                if let Ok(s) = std::str::from_utf8(&buf[start..i]) {
                    out.push(s.to_owned());
                }
                continue;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn is_alnum_lower(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit()
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let bytes: [u8; 2] = buf.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_u64_le(buf: &[u8], off: usize) -> Option<u64> {
    let bytes: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(bytes))
}

fn read_i64_le(buf: &[u8], off: usize) -> Option<i64> {
    let bytes: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(i64::from_le_bytes(bytes))
}

fn read_i32_le(buf: &[u8], off: usize) -> Option<i32> {
    let bytes: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(bytes))
}

#[derive(Clone, Copy)]
struct Shdr {
    name: usize,
    typ: u32,
    offset: usize,
    size: usize,
    link: usize,
}

fn shdrs(buf: &[u8]) -> Vec<Shdr> {
    if buf.get(0..4) != Some(b"\x7fELF") || buf.len() < 0x40 || buf[5] != 1 {
        return Vec::new();
    }
    let is64 = buf[4] == 2;
    let (shoff, ent, num) = if is64 {
        let Some(shoff) = read_u64_le(buf, 0x28) else {
            return Vec::new();
        };
        let Some(ent) = read_u16_le(buf, 0x3a) else {
            return Vec::new();
        };
        let Some(num) = read_u16_le(buf, 0x3c) else {
            return Vec::new();
        };
        (shoff as usize, ent as usize, num as usize)
    } else {
        let Some(shoff) = read_u32_le(buf, 0x20) else {
            return Vec::new();
        };
        let Some(ent) = read_u16_le(buf, 0x2e) else {
            return Vec::new();
        };
        let Some(num) = read_u16_le(buf, 0x30) else {
            return Vec::new();
        };
        (shoff as usize, ent as usize, num as usize)
    };

    let mut out = Vec::with_capacity(num);
    for i in 0..num {
        let Some(base) = shoff.checked_add(i * ent) else {
            break;
        };
        if base + ent > buf.len() {
            break;
        }
        if is64 {
            if ent < 0x2c {
                break;
            }
            let name = read_u32_le(buf, base).unwrap_or(0) as usize;
            let typ = read_u32_le(buf, base + 4).unwrap_or(0);
            let offset = read_u64_le(buf, base + 24).unwrap_or(0) as usize;
            let size = read_u64_le(buf, base + 32).unwrap_or(0) as usize;
            let link = read_u32_le(buf, base + 40).unwrap_or(0) as usize;
            out.push(Shdr {
                name,
                typ,
                offset,
                size,
                link,
            });
        } else {
            if ent < 0x1c {
                break;
            }
            let name = read_u32_le(buf, base).unwrap_or(0) as usize;
            let typ = read_u32_le(buf, base + 4).unwrap_or(0);
            let offset = read_u32_le(buf, base + 16).unwrap_or(0) as usize;
            let size = read_u32_le(buf, base + 20).unwrap_or(0) as usize;
            let link = read_u32_le(buf, base + 24).unwrap_or(0) as usize;
            out.push(Shdr {
                name,
                typ,
                offset,
                size,
                link,
            });
        }
    }
    out
}

/// Contents of ELF section `name`, `None` if missing or not ELF.
pub fn elf_section<'a>(buf: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let hdrs = shdrs(buf);
    if hdrs.is_empty() {
        return None;
    }
    let strndx_off = if buf[4] == 2 { 0x3e } else { 0x32 };
    let strndx = read_u16_le(buf, strndx_off)? as usize;
    let names_off = hdrs.get(strndx)?.offset;
    let mut want = Vec::with_capacity(name.len() + 1);
    want.extend_from_slice(name.as_bytes());
    want.push(0);
    for sh in hdrs {
        let start = names_off.checked_add(sh.name)?;
        let end = start.checked_add(want.len())?;
        if buf.get(start..end) == Some(want.as_slice()) {
            let s_end = sh.offset.checked_add(sh.size)?;
            return buf.get(sh.offset..s_end);
        }
    }
    None
}

/// `DT_NEEDED` sonames of an ELF, `[]` for static or non-ELF files.
pub fn elf_needed(buf: &[u8]) -> Vec<String> {
    let hdrs = shdrs(buf);
    if hdrs.is_empty() {
        return Vec::new();
    }
    let is64 = buf.get(4) == Some(&2);
    for sh in &hdrs {
        if sh.typ != 6 || sh.link >= hdrs.len() {
            continue;
        }
        let stroff = hdrs[sh.link].offset;
        let step = if is64 { 16 } else { 8 };
        let mut out = Vec::new();
        let mut p = sh.offset;
        while p + step <= sh.offset + sh.size && p + step <= buf.len() {
            let (tag, val) = if is64 {
                (
                    read_i64_le(buf, p).unwrap_or(0),
                    read_u64_le(buf, p + 8).unwrap_or(0) as usize,
                )
            } else {
                (
                    read_i32_le(buf, p).unwrap_or(0) as i64,
                    read_u32_le(buf, p + 4).unwrap_or(0) as usize,
                )
            };
            if tag == 0 {
                break;
            }
            if tag == 1
                && let Some(str_start) = stroff.checked_add(val)
                && str_start < buf.len()
            {
                let rest = &buf[str_start..];
                let len = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
                out.push(String::from_utf8_lossy(&rest[..len]).into_owned());
            }
            p += step;
        }
        return out;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_bounds() {
        assert_eq!(entropy(b""), 0.0);
        assert_eq!(entropy(&[0x41; 64]), 0.0);
        let all_bytes: Vec<u8> = (0u8..=255).collect();
        assert!((entropy(&all_bytes) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn xor_and_guess_roundtrip() {
        let plain = b"Hello Freya~Firmware Dump 12345!\t\n";
        let enc = xor(plain, &[0xA5]);
        let (k, score) = xor1_guess(&enc);
        assert_eq!(k, 0xA5);
        assert!(score > 0.99);
        assert_eq!(xor(&enc, &[k]), plain);
    }

    #[test]
    fn strings_extracts_runs() {
        let data = b"\x00\x01hello\x00ab\x00world123";
        assert_eq!(strings(data, 5), vec![(2, 5), (11, 8)]);
    }

    #[test]
    fn compat_tokens_matches_vendor_device() {
        let data = b"compatible = \"mediatek,mt6789-pinctrl\", \"simple-bus\";";
        assert_eq!(
            compat_tokens(data),
            vec!["mediatek,mt6789-pinctrl".to_string()]
        );
    }
}
