use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::process::ExitCode;

use clap::ArgMatches;
use object::elf::PT_LOAD;
use object::read::elf::{ElfFile, ProgramHeader};
use object::{Architecture, Endianness, Object, ObjectSection, ObjectSymbol, SymbolSection};
use yaxpeax_arch::{Decoder, U8Reader};
use yaxpeax_arm::armv8::a64::InstDecoder;

const BL_OPC: u32 = 0b100101;
const WINDOW: usize = 36;

fn cipher_spec(name: &str) -> Option<(u16, &'static str)> {
    match name {
        "EVP_aes_128_cbc" => Some((128, "cbc")),
        "EVP_aes_192_cbc" => Some((192, "cbc")),
        "EVP_aes_256_cbc" => Some((256, "cbc")),
        "EVP_aes_128_ctr" => Some((128, "ctr")),
        "EVP_aes_256_ctr" => Some((256, "ctr")),
        "EVP_aes_128_ecb" => Some((128, "ecb")),
        "EVP_aes_256_ecb" => Some((256, "ecb")),
        "EVP_aes_128_gcm" => Some((128, "gcm")),
        "EVP_aes_256_gcm" => Some((256, "gcm")),
        "EVP_rc4" => Some((128, "rc4")),
        _ => None,
    }
}

fn is_init_fn(name: &str) -> bool {
    matches!(
        name,
        "EVP_DecryptInit_ex" | "EVP_EncryptInit_ex" | "EVP_CipherInit_ex"
    )
}

#[derive(Debug, Clone)]
pub struct CipherSite {
    pub vaddr: u64,
    pub cipher: String,
    pub mode: &'static str,
    pub bits: u16,
    pub key_src: &'static str,
    pub key: Vec<u8>,
    pub iv: Vec<u8>,
    pub leads: Vec<String>,
}

impl Default for CipherSite {
    fn default() -> Self {
        Self {
            vaddr: 0,
            cipher: "?".to_owned(),
            mode: "?",
            bits: 0,
            key_src: "indirect",
            key: Vec::new(),
            iv: Vec::new(),
            leads: Vec::new(),
        }
    }
}

impl fmt::Display for CipherSite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:#x}  {}/{}  key={}",
            self.vaddr, self.cipher, self.mode, self.key_src
        )?;
        if !self.key.is_empty() {
            write!(f, " {}", hex_lower(&self.key))?;
        }
        if !self.iv.is_empty() {
            write!(f, " iv={}", hex_lower(&self.iv))?;
        }
        Ok(())
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

pub fn bl_target(word: u32, addr: u64) -> Option<u64> {
    if (word >> 26) != BL_OPC {
        return None;
    }
    let mut imm = (word & 0x03ff_ffff) as i32;
    if (imm & 0x0200_0000) != 0 {
        imm -= 0x0400_0000;
    }
    Some(addr.wrapping_add(((imm as i64) << 2) as u64))
}

fn adrp_target(word: u32, addr: u64) -> Option<(u8, u64)> {
    if (word & 0x9f00_0000) != 0x9000_0000 {
        return None;
    }
    let rd = (word & 0x1f) as u8;
    let immlo = (word >> 29) & 0x3;
    let immhi = (word >> 5) & 0x7_ffff;
    let mut imm = ((immhi << 2) | immlo) as i32;
    if (imm & 0x0010_0000) != 0 {
        imm -= 0x0020_0000;
    }
    let page = (addr & !0xfff).wrapping_add(((imm as i64) << 12) as u64);
    Some((rd, page))
}

struct ElfView<'a> {
    data: &'a [u8],
    loads: Vec<(u64, u64, u64)>,
    syms: HashMap<String, u64>,
    text: (u64, &'a [u8]),
}

impl<'a> ElfView<'a> {
    fn parse(data: &'a [u8]) -> Option<Self> {
        let file = ElfFile::<object::elf::FileHeader64<Endianness>>::parse(data).ok()?;
        if file.architecture() != Architecture::Aarch64 {
            return None;
        }
        let endian = file.endian();
        let mut loads = Vec::new();
        for ph in file.elf_program_headers() {
            if ph.p_type(endian) == PT_LOAD {
                loads.push((ph.p_vaddr(endian), ph.p_filesz(endian), ph.p_offset(endian)));
            }
        }
        let mut syms = HashMap::new();
        for sym in file.symbols().chain(file.dynamic_symbols()) {
            let Ok(name) = sym.name() else {
                continue;
            };
            let val = sym.address();
            if !name.is_empty() && val != 0 && sym.section() != SymbolSection::Undefined {
                syms.entry(name.to_owned()).or_insert(val);
            }
        }
        let text = file
            .section_by_name(".text")
            .and_then(|s| Some((s.address(), s.data().ok()?)))
            .unwrap_or((0, &[]));

        Some(Self {
            data,
            loads,
            syms,
            text,
        })
    }

    fn read(&self, vaddr: u64, size: usize) -> &[u8] {
        for &(base, flen, off) in &self.loads {
            if base <= vaddr && vaddr < base + flen {
                let start = (off + (vaddr - base)) as usize;
                let avail = (base + flen - vaddr) as usize;
                let len = size.min(avail);
                return self.data.get(start..start + len).unwrap_or(&[]);
            }
        }
        &[]
    }
}

fn is_printable(b: &[u8]) -> bool {
    b.len() >= 3 && b.iter().all(|&c| (0x20..=0x7E).contains(&c))
}

fn parse_imm(tok: &str) -> Option<u64> {
    let s = tok.trim().trim_start_matches('#');
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

fn resolve(
    elf: &ElfView<'_>,
    base: u64,
    code: &[u8],
    call_va: u64,
    cipher_addrs: &HashMap<u64, &'static str>,
) -> CipherSite {
    let mut site = CipherSite {
        vaddr: call_va,
        ..Default::default()
    };
    let start = call_va.saturating_sub(4 * WINDOW as u64).max(base);
    let slice_start = (start - base) as usize;
    let slice_end = ((call_va - base) as usize + 4).min(code.len());
    let slice = &code[slice_start..slice_end];

    let decoder = InstDecoder::default();
    let mut adrp: HashMap<String, u64> = HashMap::new();
    let mut ptr: HashMap<String, u64> = HashMap::new();
    let mut seen_leads: HashSet<String> = HashSet::new();

    for (idx, chunk) in slice.as_chunks::<4>().0.iter().enumerate() {
        let addr = start + (idx as u64) * 4;
        let word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if let Some((rd, page)) = adrp_target(word, addr) {
            adrp.insert(format!("x{rd}"), page);
            continue;
        }
        if let Some(t) = bl_target(word, addr) {
            if let Some(&cname) = cipher_addrs.get(&t)
                && let Some((bits, mode)) = cipher_spec(cname)
            {
                site.cipher = cname.to_owned();
                site.bits = bits;
                site.mode = mode;
            }
            continue;
        }
        let mut reader = U8Reader::new(chunk);
        let Ok(ins) = decoder.decode(&mut reader) else {
            continue;
        };
        let text = ins.to_string();
        let mut parts = text.splitn(2, ' ');
        let mnemonic = parts.next().unwrap_or("");
        let ops: Vec<&str> = parts
            .next()
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();

        if mnemonic == "add"
            && ops.len() == 3
            && ops[0] == ops[1]
            && let Some(&page) = adrp.get(ops[1])
            && let Some(imm) = parse_imm(ops[2])
        {
            let resolved = page.wrapping_add(imm);
            ptr.insert(ops[0].to_owned(), resolved);
            let raw_lead = elf.read(resolved, 48);
            let nul = raw_lead
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(raw_lead.len());
            let lead = &raw_lead[..nul];
            if is_printable(lead) {
                let s = String::from_utf8_lossy(lead).into_owned();
                if seen_leads.insert(s.clone()) {
                    site.leads.push(s);
                }
            }
        } else if matches!(mnemonic, "mov" | "add")
            && !ops.is_empty()
            && matches!(ops[0], "x3" | "x4")
        {
            let reg = ops[0];
            if mnemonic == "add" && ops.get(1) == Some(&"sp") {
                site.key_src = "runtime";
            } else if mnemonic == "mov" && ops.len() == 2 && ops[1] == "xzr" {
                ptr.remove(reg);
            }
        }
    }

    if let Some(&key_va) = ptr.get("x3")
        && site.bits > 0
    {
        let k = elf.read(key_va, (site.bits / 8) as usize);
        if !k.is_empty() {
            site.key = k.to_vec();
            site.key_src = "static";
        }
    }
    if let Some(&iv_va) = ptr.get("x4") {
        let iv = elf.read(iv_va, 16);
        if !iv.is_empty() {
            site.iv = iv.to_vec();
        }
    }
    site
}

pub fn analyze(path: &str) -> Vec<CipherSite> {
    let Ok(data) = fs::read(path) else {
        return Vec::new();
    };
    let Some(elf) = ElfView::parse(&data) else {
        return Vec::new();
    };
    let init_addrs: HashSet<u64> = elf
        .syms
        .iter()
        .filter(|(n, _)| is_init_fn(n))
        .map(|(_, &a)| a)
        .collect();
    if init_addrs.is_empty() {
        return Vec::new();
    }
    let cipher_addrs: HashMap<u64, &'static str> = elf
        .syms
        .iter()
        .filter_map(|(n, &a)| {
            cipher_spec(n).map(|_| {
                let static_name = match n.as_str() {
                    "EVP_aes_128_cbc" => "EVP_aes_128_cbc",
                    "EVP_aes_192_cbc" => "EVP_aes_192_cbc",
                    "EVP_aes_256_cbc" => "EVP_aes_256_cbc",
                    "EVP_aes_128_ctr" => "EVP_aes_128_ctr",
                    "EVP_aes_256_ctr" => "EVP_aes_256_ctr",
                    "EVP_aes_128_ecb" => "EVP_aes_128_ecb",
                    "EVP_aes_256_ecb" => "EVP_aes_256_ecb",
                    "EVP_aes_128_gcm" => "EVP_aes_128_gcm",
                    "EVP_aes_256_gcm" => "EVP_aes_256_gcm",
                    _ => "EVP_rc4",
                };
                (a, static_name)
            })
        })
        .collect();

    let (base, code) = elf.text;
    let mut sites = Vec::new();
    for (idx, chunk) in code.as_chunks::<4>().0.iter().enumerate() {
        let addr = base + (idx as u64) * 4;
        let word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if let Some(tgt) = bl_target(word, addr)
            && init_addrs.contains(&tgt)
        {
            sites.push(resolve(&elf, base, code, addr, &cipher_addrs));
        }
    }
    sites
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    if std::env::var_os("RUST_ANYTHING_UNIT_HUNT").as_deref() == Some(OsStr::new("original")) {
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

    let mut elfs = Vec::new();
    for a in args {
        let s = a.to_string_lossy();
        if s.starts_with('-') {
            return None;
        }
        elfs.push(s.into_owned());
    }

    for path in elfs {
        let sites = analyze(&path);
        println!("== {path}");
        if sites.is_empty() {
            println!("   no EVP cipher-init sites (not aarch64, or no static BoringSSL)");
        }
        for s in sites {
            println!("   {s}");
            if !s.leads.is_empty() {
                let end = s.leads.len().min(8);
                println!("      leads: {}", s.leads[..end].join(", "));
            }
        }
    }
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bl_decode() {
        assert_eq!(bl_target(0x9400_0001, 0x1000), Some(0x1004));
        assert_eq!(bl_target(0x97ff_ffff, 0x1004), Some(0x1000));
        assert_eq!(bl_target(0xd503_201f, 0x1000), None);
    }
}
