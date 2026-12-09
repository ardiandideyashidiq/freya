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
