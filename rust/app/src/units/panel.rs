use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::process::ExitCode;

use clap::ArgMatches;
use object::elf::SHT_NOBITS;
use object::read::elf::{ElfFile64, FileHeader, Rela, SectionHeader, Sym};
use object::{Endianness, SectionIndex};
use yaxpeax_arch::{Decoder, U8Reader};
use yaxpeax_arm::armv8::a64::InstDecoder;

const UDELAY_MULT: u64 = 0x10c7;

fn dsi_kind(callee: &str) -> Option<&'static str> {
    match callee {
        "mipi_dsi_dcs_write_buffer" | "mipi_dsi_dcs_write" => Some("dcs"),
        "mipi_dsi_generic_write" => Some("gen"),
        _ => None,
    }
}

fn is_show(callee: &str) -> bool {
    matches!(
        callee,
        "gpiod_set_value"
            | "gpiod_set_value_cansleep"
            | "devm_gpiod_get"
            | "devm_gpiod_get_index"
            | "mtk_panel_i2c_write_bytes"
            | "msleep"
            | "usleep_range"
            | "usleep_range_state"
            | "regulator_enable"
            | "regulator_disable"
    )
}

fn is_keep(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "str"
            | "stp"
            | "strb"
            | "strh"
            | "stur"
            | "cmp"
            | "cmn"
            | "tst"
            | "tbz"
            | "tbnz"
            | "cbz"
            | "cbnz"
            | "b"
            | "ret"
            | "nop"
    )
}

fn reloc_kind(r_type: u32) -> Option<&'static str> {
    match r_type {
        275 => Some("page"),
        277 => Some("lo12"),
        282 | 283 => Some("call"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct Step {
    pub offset: u64,
    pub text: String,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#06x}  {}", self.offset, self.text)
    }
}

#[derive(Clone)]
enum RegVal {
    Imm(u64),
    Ptr(String, i64),
}

struct Ko<'a> {
    data: &'a [u8],
    elf: ElfFile64<'a, Endianness>,
    rela: HashMap<usize, HashMap<u64, (&'static str, String, i64)>>,
}

impl<'a> Ko<'a> {
    fn parse(data: &'a [u8]) -> Result<Self, String> {
        let elf = ElfFile64::<Endianness>::parse(data).map_err(|e| e.to_string())?;
        let endian = elf.endian();
        let header = elf.elf_header();
        let sections = header.sections(endian, data).map_err(|e| e.to_string())?;
        let symtab = sections
            .symbols(endian, data, object::elf::SHT_SYMTAB)
            .map_err(|e| e.to_string())?;
        let mut rela: HashMap<usize, HashMap<u64, (&'static str, String, i64)>> = HashMap::new();

        for sh in sections.iter() {
            if let Ok(Some((relas, _))) = sh.rela(endian, data) {
                let target_sec = sh.sh_info(endian) as usize;
                let table = rela.entry(target_sec).or_default();
                for r in relas {
                    let Some(kind) = reloc_kind(r.r_type(endian, false)) else {
                        continue;
                    };
                    let sym_idx = r.r_sym(endian, false) as usize;
                    let Ok(sym) = symtab.symbol(object::SymbolIndex(sym_idx)) else {
                        continue;
                    };
                    let addend = r.r_addend(endian);
                    let sym_name = sym
                        .name(endian, symtab.strings())
                        .ok()
                        .and_then(|n| std::str::from_utf8(n).ok())
                        .unwrap_or("");
                    if !sym_name.is_empty() {
                        table.insert(r.r_offset(endian), (kind, sym_name.to_owned(), addend));
                    } else {
                        let shndx = sym.st_shndx(endian) as usize;
                        let sec_name = sections
                            .section(SectionIndex(shndx))
                            .ok()
                            .and_then(|s| sections.section_name(endian, s).ok())
                            .and_then(|n| std::str::from_utf8(n).ok())
                            .unwrap_or("")
                            .to_owned();
                        table.insert(
                            r.r_offset(endian),
                            (kind, sec_name, addend + sym.st_value(endian) as i64),
                        );
                    }
                }
            }
        }
        Ok(Self { data, elf, rela })
    }

    fn read_target(&self, target: &str, add: i64, n: usize) -> &[u8] {
        let endian = self.elf.endian();
        let sections = self.elf.elf_section_table();
        let mut sec_and_off: Option<(usize, usize)> = None;
        for (idx, sh) in sections.iter().enumerate() {
            if let Ok(name) = sections.section_name(endian, sh)
                && name == target.as_bytes()
            {
                sec_and_off = Some((idx, add.max(0) as usize));
                break;
            }
        }
        if sec_and_off.is_none()
            && let Ok(symtab) = sections.symbols(endian, self.data, object::elf::SHT_SYMTAB)
        {
            for sym in symtab.iter() {
                if let Ok(name) = sym.name(endian, symtab.strings())
                    && name == target.as_bytes()
                {
                    let shndx = sym.st_shndx(endian) as usize;
                    let off = (add + sym.st_value(endian) as i64).max(0) as usize;
                    sec_and_off = Some((shndx, off));
                    break;
                }
            }
        }
        let Some((idx, off)) = sec_and_off else {
            return &[];
        };
        let Ok(sh) = sections.section(SectionIndex(idx)) else {
            return &[];
        };
        if sh.sh_type(endian) == SHT_NOBITS {
            return &[];
        }
        let Ok(sec_data) = sh.data(endian, self.data) else {
            return &[];
        };
        let end = off.saturating_add(n).min(sec_data.len());
        sec_data.get(off..end).unwrap_or(&[])
    }

    fn cstr(&self, target: &str, add: i64) -> String {
        let raw = self.read_target(target, add, 64);
        let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..nul]).into_owned()
    }
}

fn xreg(reg: &str) -> String {
    if (reg.starts_with('w') || reg.starts_with('x'))
        && reg.len() > 1
        && reg[1..].bytes().all(|b| b.is_ascii_digit())
    {
        format!("x{}", &reg[1..])
    } else {
        reg.to_owned()
    }
}

fn parse_imm(tok: &str) -> Option<u64> {
    let s = tok.trim().trim_start_matches('#');
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

pub fn record(out: &mut Vec<Step>, offset: u64, text: &str, callee: &str) {
    let prev = out.last().map(|s| s.text.clone()).unwrap_or_default();
    if dsi_kind(callee).is_some()
        && text.contains('?')
        && (prev.starts_with("dcs") || prev.starts_with("gen"))
    {
        let kind = dsi_kind(callee).unwrap_or("dcs");
        out.push(Step {
            offset,
            text: format!("{kind} (other arm of the write above)"),
        });
    } else if text.starts_with("udelay") && prev.split(" x").next() == Some(text) {
        let count = prev
            .split(" x")
            .nth(1)
            .and_then(|n| n.parse::<usize>().ok())
            .map(|n| n + 1)
            .unwrap_or(2);
        if let Some(last) = out.last_mut() {
            last.text = format!("{text} x{count}");
        }
    } else if !text.is_empty() {
        out.push(Step {
            offset,
            text: text.to_owned(),
        });
    }
}

fn fmt_arg(ko: &Ko<'_>, v: Option<&RegVal>) -> String {
    match v {
        Some(RegVal::Imm(n)) => n.to_string(),
        Some(RegVal::Ptr(target, add)) => format!("'{}'", ko.cstr(target, *add)),
        None => "?".to_owned(),
    }
}

fn hex_spaced(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn fmt_call(ko: &Ko<'_>, callee: &str, reg: &HashMap<String, RegVal>) -> String {
    if let Some(kind) = dsi_kind(callee) {
        if let (Some(RegVal::Ptr(t, a)), Some(RegVal::Imm(n))) = (reg.get("x1"), reg.get("x2")) {
            let bytes = ko.read_target(t, *a, *n as usize);
            return format!("{kind} {}", hex_spaced(bytes));
        }
        return format!("{kind} ?");
    }
    if callee == "__const_udelay" {
        return match reg.get("x0") {
            Some(RegVal::Imm(v)) => format!("udelay {}", v / UDELAY_MULT),
            _ => "udelay ?".to_owned(),
        };
    }
    if is_show(callee) {
        let args = ["x0", "x1", "x2"]
            .iter()
            .map(|r| fmt_arg(ko, reg.get(*r)))
            .collect::<Vec<_>>()
            .join(", ");
        return format!("{callee}({args})");
    }
    String::new()
}

fn trace_sym(ko: &Ko<'_>, shndx: usize, start: u64, size: u64) -> Vec<Step> {
    let endian = ko.elf.endian();
    let Ok(sh) = ko.elf.elf_section_table().section(SectionIndex(shndx)) else {
        return Vec::new();
    };
    let Ok(sec_data) = sh.data(endian, ko.data) else {
        return Vec::new();
    };
    let s = start as usize;
    let e = (start + size) as usize;
    let Some(code) = sec_data.get(s..e) else {
        return Vec::new();
    };
    let rel = ko.rela.get(&shndx);
    let decoder = InstDecoder::default();
    let mut reg: HashMap<String, RegVal> = HashMap::new();
    let mut out = Vec::new();

    for (idx, chunk) in code.as_chunks::<4>().0.iter().enumerate() {
        let addr = start + (idx as u64) * 4;
        let mut reader = U8Reader::new(chunk);
        let Ok(ins) = decoder.decode(&mut reader) else {
            break;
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
        let dst = ops.first().map(|o| xreg(o));

        if let Some(r) = rel.and_then(|m| m.get(&addr)) {
            if r.0 == "call" {
                let call_text = fmt_call(ko, &r.1, &reg);
                record(&mut out, addr - start, &call_text, &r.1);
                for x in ["x0", "x1", "x2", "x3"] {
                    reg.remove(x);
                }
            } else if let Some(ref d) = dst {
                reg.insert(d.clone(), RegVal::Ptr(r.1.clone(), r.2));
            }
            continue;
        }

        if (mnemonic == "mov" || mnemonic == "movz")
            && ops.len() == 2
            && let Some(ref d) = dst
        {
            let src = ops[1];
            if src.starts_with('#')
                && let Some(v) = parse_imm(src)
            {
                reg.insert(d.clone(), RegVal::Imm(v));
            } else if matches!(src, "wzr" | "xzr") {
                reg.insert(d.clone(), RegVal::Imm(0));
            } else if let Some(val) = reg.get(&xreg(src)).cloned() {
                reg.insert(d.clone(), val);
            } else {
                reg.remove(d);
            }
        } else if mnemonic == "orr"
            && ops.len() == 3
            && matches!(ops[1], "wzr" | "xzr")
            && let Some(ref d) = dst
        {
            let src = ops[2];
            if matches!(src, "wzr" | "xzr") {
                reg.insert(d.clone(), RegVal::Imm(0));
            } else if let Some(val) = reg.get(&xreg(src)).cloned() {
                reg.insert(d.clone(), val);
            } else {
                reg.remove(d);
            }
        } else if mnemonic == "movk"
            && let Some(ref d) = dst
            && let Some(RegVal::Imm(cur)) = reg.get(d).cloned()
            && ops.len() >= 2
            && let Some(imm) = parse_imm(ops[1])
        {
            let shift = ops
                .get(2)
                .and_then(|s| s.split('#').nth(1))
                .and_then(parse_imm)
                .unwrap_or(0);
            reg.insert(d.clone(), RegVal::Imm(cur | (imm << shift)));
        } else if mnemonic == "add"
            && ops.len() == 3
            && ops[2].starts_with('#')
            && let Some(ref d) = dst
            && let Some(RegVal::Ptr(target, add)) = reg.get(&xreg(ops[1])).cloned()
            && let Some(imm) = parse_imm(ops[2])
        {
            reg.insert(d.clone(), RegVal::Ptr(target, add + imm as i64));
        } else if let Some(ref d) = dst
            && !is_keep(mnemonic)
        {
            reg.remove(d);
        }
    }
    out
}

pub fn functions(path: &str) -> Result<Vec<(String, usize, usize)>, String> {
    let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let ko = Ko::parse(&data)?;
    let endian = ko.elf.endian();
    let symtab = ko
        .elf
        .elf_section_table()
        .symbols(endian, &data, object::elf::SHT_SYMTAB)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for sym in symtab.iter() {
        if sym.st_type() != object::elf::STT_FUNC {
            continue;
        }
        let shndx = sym.st_shndx(endian) as usize;
        if shndx == 0 || shndx >= 0xff00 {
            continue;
        }
        let Ok(name) = sym
            .name(endian, symtab.strings())
            .map(|b| String::from_utf8_lossy(b).into_owned())
        else {
            continue;
        };
        let steps = trace_sym(&ko, shndx, sym.st_value(endian), sym.st_size(endian));
        if !steps.is_empty() {
            let dsi = steps
                .iter()
                .filter(|s| s.text.starts_with("dcs") || s.text.starts_with("gen"))
                .count();
            out.push((name, dsi, steps.len()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

pub fn trace(path: &str, func: &str) -> Result<Vec<Step>, String> {
    let data = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let ko = Ko::parse(&data)?;
    let endian = ko.elf.endian();
    let symtab = ko
        .elf
        .elf_section_table()
        .symbols(endian, &data, object::elf::SHT_SYMTAB)
        .map_err(|e| e.to_string())?;
    for sym in symtab.iter() {
        if sym.st_type() != object::elf::STT_FUNC {
            continue;
        }
        let shndx = sym.st_shndx(endian) as usize;
        if shndx == 0 || shndx >= 0xff00 {
            continue;
        }
        let Ok(name) = sym.name(endian, symtab.strings()) else {
            continue;
        };
        if name == func.as_bytes() {
            return Ok(trace_sym(
                &ko,
                shndx,
                sym.st_value(endian),
                sym.st_size(endian),
            ));
        }
    }
    Err(format!("{func}: not a function defined in {path}"))
}

pub fn run(matches: &ArgMatches) -> Option<ExitCode> {
    let args: Vec<&OsString> = matches
        .get_many::<OsString>("args")
        .into_iter()
        .flatten()
        .collect();

    let mut ko: Option<String> = None;
    let mut func: Option<String> = None;
    for a in args {
        let s = a.to_string_lossy();
        if s.starts_with('-') {
            return None;
        }
        if ko.is_none() {
            ko = Some(s.into_owned());
        } else if func.is_none() {
            func = Some(s.into_owned());
        } else {
            return None;
        }
    }
    let ko = ko?;

    if let Some(f) = func {
        match trace(&ko, &f) {
            Ok(steps) => {
                for s in steps {
                    println!("{s}");
                }
                Some(ExitCode::SUCCESS)
            }
            Err(e) => {
                eprintln!("freya panel: {e}");
                Some(ExitCode::from(1))
            }
        }
    } else {
        match functions(&ko) {
            Ok(list) => {
                for (name, dsi, steps) in list {
                    println!("{name:<32} dsi={dsi:<4} steps={steps}");
                }
                Some(ExitCode::SUCCESS)
            }
            Err(e) => {
                eprintln!("freya panel: {e}");
                Some(ExitCode::from(1))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_merges_delays_and_branch_twin() {
        let mut out = Vec::new();
        record(&mut out, 0x0, "dcs 11 00", "mipi_dsi_dcs_write_buffer");
        record(&mut out, 0x4, "dcs ?", "mipi_dsi_dcs_write_buffer");
        record(&mut out, 0x8, "udelay 5", "__const_udelay");
        record(&mut out, 0xc, "udelay 5", "__const_udelay");
        assert_eq!(out.len(), 3);
        assert_eq!(out[1].text, "dcs (other arm of the write above)");
        assert_eq!(out[2].text, "udelay 5 x2");
    }
}
