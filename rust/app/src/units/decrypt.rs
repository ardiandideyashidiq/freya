use std::ffi::OsString;
use std::fs;
use std::process::ExitCode;

use aes::cipher::{
    AsyncStreamCipher, BlockDecryptMut, BlockSizeUser, KeyInit, KeyIvInit, StreamCipher,
    generic_array::GenericArray, typenum::U16,
};
use aes::{Aes128, Aes192, Aes256};
use clap::ArgMatches;

use crate::core::{native, verify};

const ENCRY_MNN_HEADER: usize = 0x30;

#[derive(Debug, Clone)]
pub struct DecResult {
    pub data: Vec<u8>,
    pub scheme: String,
    pub confirmed: Option<&'static str>,
}

impl DecResult {
    pub fn ok(&self) -> bool {
        self.confirmed.is_some()
    }
}

fn unpad(data: &[u8]) -> Vec<u8> {
    if let Some(&n) = data.last() {
        let n_usize = n as usize;
        if (1..=16).contains(&n_usize)
            && data.len() >= n_usize
            && data[data.len() - n_usize..].iter().all(|&b| b == n)
        {
            return data[..data.len() - n_usize].to_vec();
        }
    }
    data.to_vec()
}

fn decrypt_cbc<C>(data: &[u8], key: &[u8], iv: &[u8]) -> Result<Vec<u8>, String>
where
    C: aes::cipher::BlockDecryptMut + aes::cipher::BlockCipher + KeyInit,
{
    if !data.len().is_multiple_of(16) {
        return Err("Data must be padded to 16 byte boundary in CBC mode".to_owned());
    }
    let mut dec = cbc::Decryptor::<C>::new_from_slices(key, iv).map_err(|e| e.to_string())?;
    let mut buf = data.to_vec();
    for chunk in buf.as_chunks_mut::<16>().0 {
        dec.decrypt_block_mut(GenericArray::from_mut_slice(chunk));
    }
    Ok(unpad(&buf))
}

fn decrypt_ecb<C>(data: &[u8], key: &[u8]) -> Result<Vec<u8>, String>
where
    C: aes::cipher::BlockDecryptMut + aes::cipher::BlockCipher + KeyInit,
{
    if !data.len().is_multiple_of(16) {
        return Err("Data must be padded to 16 byte boundary in ECB mode".to_owned());
    }
    let mut dec = ecb::Decryptor::<C>::new_from_slice(key).map_err(|e| e.to_string())?;
    let mut buf = data.to_vec();
    for chunk in buf.as_chunks_mut::<16>().0 {
        dec.decrypt_block_mut(GenericArray::from_mut_slice(chunk));
    }
    Ok(unpad(&buf))
}

fn decrypt_ctr<C>(data: &[u8], key: &[u8], iv: &[u8]) -> Result<Vec<u8>, String>
where
    C: aes::cipher::BlockCipher
        + aes::cipher::BlockEncrypt
        + KeyInit
        + BlockSizeUser<BlockSize = U16>,
{
    let mut dec = ctr::Ctr128BE::<C>::new_from_slices(key, iv).map_err(|e| e.to_string())?;
    let mut buf = data.to_vec();
    dec.apply_keystream(&mut buf);
    Ok(buf)
}

fn decrypt_cfb<C>(data: &[u8], key: &[u8], iv: &[u8]) -> Result<Vec<u8>, String>
where
    C: aes::cipher::BlockCipher + aes::cipher::BlockEncrypt + KeyInit,
{
    let dec = cfb8::Decryptor::<C>::new_from_slices(key, iv).map_err(|e| e.to_string())?;
    let mut buf = data.to_vec();
    dec.decrypt(&mut buf);
    Ok(buf)
}

pub fn aes_decrypt(data: &[u8], key: &[u8], mode: &str, iv: &[u8]) -> Result<Vec<u8>, String> {
    let mode_low = mode.to_ascii_lowercase();
    match (key.len(), mode_low.as_str()) {
        (16, "cbc") => decrypt_cbc::<Aes128>(data, key, iv),
        (24, "cbc") => decrypt_cbc::<Aes192>(data, key, iv),
        (32, "cbc") => decrypt_cbc::<Aes256>(data, key, iv),
        (16, "ecb") => decrypt_ecb::<Aes128>(data, key),
        (24, "ecb") => decrypt_ecb::<Aes192>(data, key),
        (32, "ecb") => decrypt_ecb::<Aes256>(data, key),
        (16, "ctr") => decrypt_ctr::<Aes128>(data, key, iv),
        (24, "ctr") => decrypt_ctr::<Aes192>(data, key, iv),
        (32, "ctr") => decrypt_ctr::<Aes256>(data, key, iv),
        (16, "cfb") => decrypt_cfb::<Aes128>(data, key, iv),
        (24, "cfb") => decrypt_cfb::<Aes192>(data, key, iv),
        (32, "cfb") => decrypt_cfb::<Aes256>(data, key, iv),
        (_, "cbc" | "ecb" | "ctr" | "cfb") => {
            Err(format!("Incorrect AES key length ({} bytes)", key.len()))
        }
        _ => Err(format!("unknown AES mode: {mode_low}")),
    }
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "kept for decrypt.py API parity")
)]
pub fn rc4_decrypt(data: &[u8], key: &[u8]) -> Result<Vec<u8>, String> {
    if key.is_empty() || key.len() > 256 {
        return Err(format!("Incorrect RC4 key length ({} bytes)", key.len()));
    }
    let mut s: [u8; 256] = core::array::from_fn(|i| i as u8);
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let mut i: u8 = 0;
    let mut j: u8 = 0;
    let mut out = data.to_vec();
    for b in &mut out {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        let k = s[s[i as usize].wrapping_add(s[j as usize]) as usize];
        *b ^= k;
    }
    Ok(out)
}

pub fn encry_mnn(blob: &[u8], key: &[u8], mode: &str, iv: &[u8]) -> Result<DecResult, String> {
    let body = blob.get(ENCRY_MNN_HEADER..).unwrap_or(&[]);
    let plain = aes_decrypt(body, key, mode, iv)?;
    let confirmed = verify::sniff(&plain);
    Ok(DecResult {
        data: plain,
        scheme: format!("encry_mnn/aes-{}-{mode}", key.len() * 8),
        confirmed,
    })
}

pub fn xenc(blob: &[u8], key: &[u8], iv: &[u8]) -> Result<DecResult, String> {
    let plain = aes_decrypt(blob, key, "cbc", iv)?;
    let confirmed = verify::sniff(&plain);
    Ok(DecResult {
        data: plain,
        scheme: "xenc/aes-128-cbc".to_owned(),
        confirmed,
    })
}

pub fn brute_xor(blob: &[u8]) -> Option<DecResult> {
    let (key, score) = native::xor1_guess(&blob[..blob.len().min(65536)]);
    if score < 0.9 {
        return None;
    }
    let plain = native::xor(blob, &[key]);
    let confirmed = verify::sniff(&plain);
    Some(DecResult {
        data: plain,
        scheme: format!("xor/0x{key:02x}"),
        confirmed,
    })
}

pub fn try_all(blob: &[u8], key: Option<&[u8]>) -> Vec<DecResult> {
    let mut out = Vec::new();
    if let Some(x) = brute_xor(blob)
        && x.ok()
    {
        out.push(x);
    }
    if let Some(k) = key {
        let iv = [0u8; 16];
        for mode in ["cbc", "ecb", "ctr"] {
            if let Ok(plain) = aes_decrypt(blob, k, mode, &iv)
                && let Some(fmt) = verify::sniff(&plain)
            {
                out.push(DecResult {
                    data: plain,
                    scheme: format!("aes-{}-{mode}", k.len() * 8),
                    confirmed: Some(fmt),
                });
            }
        }
    }
    out
}

pub fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return Err("non-hexadecimal number found in fromhex() arg".to_owned());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut file: Option<String> = None;
    let mut key_hex: Option<String> = None;
    let mut iv_hex: Option<String> = None;
    let mut mode = String::from("cbc");
    let mut format: Option<String> = None;
    let mut out_path: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "-k" | "--key" => {
                i += 1;
                key_hex = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            "--iv" => {
                i += 1;
                iv_hex = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            "-m" | "--mode" => {
                i += 1;
                mode = args.get(i)?.to_string_lossy().into_owned();
                if !matches!(mode.as_str(), "cbc" | "ecb" | "ctr" | "cfb") {
                    return None;
                }
            }
            "-F" | "--format" => {
                i += 1;
                let f = args.get(i)?.to_string_lossy().into_owned();
                if !matches!(f.as_str(), "xenc" | "encry-mnn") {
                    return None;
                }
                format = Some(f);
            }
            "-o" | "--out" => {
                i += 1;
                out_path = Some(args.get(i)?.to_string_lossy().into_owned());
            }
            _ if s.starts_with('-') => return None,
            _ => {
                if file.is_none() {
                    file = Some(s.into_owned());
                } else {
                    return None;
                }
            }
        }
        i += 1;
    }
    let file = file?;

    let blob = match fs::read(&file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("freya decrypt: {file}: {e}");
            return Some(ExitCode::from(1));
        }
    };
    let key = match key_hex {
        Some(ref h) => match decode_hex(h) {
            Ok(k) => Some(k),
            Err(e) => {
                eprintln!("freya decrypt: {e}");
                return Some(ExitCode::from(1));
            }
        },
        None => None,
    };
    let iv = match iv_hex {
        Some(ref h) => match decode_hex(h) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("freya decrypt: {e}");
                return Some(ExitCode::from(1));
            }
        },
        None => vec![0u8; 16],
    };

    let mut res: Option<DecResult> = None;
    if let Some(ref k) = key {
        let r = match format.as_deref() {
            Some("xenc") => xenc(&blob, k, &iv),
            Some("encry-mnn") => encry_mnn(&blob, k, &mode, &iv),
            None => aes_decrypt(&blob, k, &mode, &iv).map(|plain| {
                let confirmed = verify::sniff(&plain);
                DecResult {
                    data: plain,
                    scheme: format!("aes-{}-{mode}", k.len() * 8),
                    confirmed,
                }
            }),
            Some(_) => unreachable!(),
        };
        match r {
            Ok(val) => res = Some(val),
            Err(e) => {
                eprintln!("freya decrypt: {e}");
                return Some(ExitCode::from(1));
            }
        }
    }

    let res = match res {
        Some(r) => r,
        None => {
            let mut results = try_all(&blob, key.as_deref());
            if results.is_empty() {
                eprintln!(
                    "no scheme produced recognisable plaintext; key likely runtime-derived (see `freya hunt`)"
                );
                return Some(ExitCode::from(2));
            }
            results.remove(0)
        }
    };

    let out = out_path.unwrap_or_else(|| format!("{file}.dec"));
    if let Err(e) = fs::write(&out, &res.data) {
        eprintln!("freya decrypt: {out}: {e}");
        return Some(ExitCode::from(1));
    }
    let status = match res.confirmed {
        Some(fmt) => format!("confirmed {fmt}"),
        None => "UNCONFIRMED (check output)".to_owned(),
    };
    println!(
        "{}: wrote {} bytes -> {out} [{status}]",
        res.scheme,
        res.data.len()
    );
    Some(if res.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    #[test]
    fn aes_cbc_roundtrip_and_confirm() {
        let key = b"0123456789abcdef";
        let iv = b"fedcba9876543210";
        let plain = b"{\"hello\": \"freya\", \"ok\": true}\n";
        let pad_len = 16 - (plain.len() % 16);
        let mut padded = plain.to_vec();
        padded.resize(plain.len() + pad_len, pad_len as u8);

        let mut enc = cbc::Encryptor::<Aes128>::new_from_slices(key, iv).unwrap();
        for chunk in padded.as_chunks_mut::<16>().0 {
            enc.encrypt_block_mut(GenericArray::from_mut_slice(chunk));
        }

        let got = aes_decrypt(&padded, key, "cbc", iv).unwrap();
        assert_eq!(got, plain);
        assert_eq!(verify::sniff(&got), Some("json"));
    }

    #[test]
    fn unpad_and_modes_and_envelopes() {
        let key = b"0123456789abcdef";
        let iv = b"fedcba9876543210";

        // Unaligned CBC/ECB must fail
        assert!(aes_decrypt(b"short", key, "cbc", iv).is_err());
        assert!(aes_decrypt(b"short", key, "ecb", iv).is_err());

        // CTR & CFB & RC4 roundtrips
        let msg = b"<?xml version=\"1.0\"?><root/>";
        let ctr_enc = aes_decrypt(msg, key, "ctr", iv).unwrap();
        assert_eq!(aes_decrypt(&ctr_enc, key, "ctr", iv).unwrap(), msg);

        let rc4_enc = rc4_decrypt(msg, key).unwrap();
        assert_eq!(rc4_decrypt(&rc4_enc, key).unwrap(), msg);

        // encry_mnn skips 0x30-byte header
        let mut blob = vec![0u8; ENCRY_MNN_HEADER];
        blob.extend_from_slice(&ctr_enc);
        let res = encry_mnn(&blob, key, "ctr", iv).unwrap();
        assert_eq!(res.data, msg);
        assert_eq!(res.confirmed, Some("xml"));
    }
}
