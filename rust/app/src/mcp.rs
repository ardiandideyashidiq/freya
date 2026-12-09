use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::process::ExitCode;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router, transport::stdio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::core::{native, verify};
use crate::units::{
    blobs, bringup, decrypt, dts, hals, hunt, ident, info, lk, mods, panel, scan, strings,
};

#[derive(Deserialize, JsonSchema)]
struct ScanParams {
    #[schemars(description = "Path to extracted firmware dump directory")]
    dump: String,
    #[schemars(description = "Minimum file size in bytes (default 64)")]
    min_size: Option<u64>,
    #[schemars(description = "Return only encrypted candidates")]
    encrypted_only: Option<bool>,
    #[schemars(description = "Maximum number of records to return")]
    limit: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct ScanRecordOut {
    path: String,
    label: String,
    size: u64,
    entropy: f64,
    encrypted: bool,
    note: String,
}

#[derive(Serialize, JsonSchema)]
struct ScanOutput {
    total_files: usize,
    encrypted_count: usize,
    elf_count: usize,
    records: Vec<ScanRecordOut>,
}

#[derive(Deserialize, JsonSchema)]
struct IdentParams {
    #[schemars(description = "File paths to identify")]
    files: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct IdentItemOut {
    path: String,
    label: String,
    likely_encrypted: bool,
    entropy: f64,
    size: usize,
    note: String,
}

#[derive(Serialize, JsonSchema)]
struct IdentOutput {
    items: Vec<IdentItemOut>,
}

#[derive(Deserialize, JsonSchema)]
struct InfoParams {
    #[schemars(description = "Path to extracted firmware dump directory")]
    dump: String,
}

#[derive(Serialize, JsonSchema)]
struct InfoRowOut {
    key: String,
    values: BTreeMap<String, String>,
}

#[derive(Serialize, JsonSchema)]
struct InfoOutput {
    rows: Vec<InfoRowOut>,
}

#[derive(Deserialize, JsonSchema)]
struct ModsParams {
    #[schemars(description = "Directory containing .ko kernel modules")]
    dir: String,
    #[schemars(description = "Only return modules requesting firmware")]
    fw: Option<bool>,
    #[schemars(description = "Maximum number of modules to return")]
    limit: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct ModOut {
    name: String,
    description: String,
    vermagic: String,
    compats: Vec<String>,
    firmware: Vec<String>,
    depends: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct ModsOutput {
    total: usize,
    modules: Vec<ModOut>,
}

#[derive(Deserialize, JsonSchema)]
struct HalsParams {
    #[schemars(description = "Path to extracted firmware dump directory")]
    dump: String,
}

#[derive(Serialize, JsonSchema)]
struct HalOut {
    fmt: String,
    name: String,
    versions: Vec<String>,
    instances: Vec<String>,
    exact: bool,
    binaries: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct HalsOutput {
    hals: Vec<HalOut>,
}

#[derive(Deserialize, JsonSchema)]
struct BlobsParams {
    #[schemars(description = "Path to extracted firmware dump directory")]
    dump: String,
    #[schemars(description = "Dump-relative ELF paths")]
    roots: Option<Vec<String>>,
    #[schemars(description = "Add binaries serving every HAL whose name contains this")]
    hal: Option<String>,
    #[schemars(description = "Resolve all served HALs, grouped with shared libs")]
    all: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct BlobSectionOut {
    title: String,
    files: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct BlobsOutput {
    sections: Vec<BlobSectionOut>,
    shared: Vec<String>,
    blobs: Vec<String>,
    system: Vec<String>,
    missing: BTreeMap<String, String>,
    unserved: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct DtsParams {
    #[schemars(description = "DTB or DTS file paths")]
    files: Vec<String>,
    #[schemars(description = "List compatible strings")]
    compat: Option<bool>,
    #[schemars(description = "Mainline Linux source tree path")]
    linux: Option<String>,
    #[schemars(description = "Stock module directory path")]
    mods: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct DtsCompatOut {
    string: String,
    count: usize,
    bound: Option<bool>,
    drivers: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct DtsFileOut {
    input: String,
    dts_path: String,
    compatibles: Vec<DtsCompatOut>,
}

#[derive(Serialize, JsonSchema)]
struct DtsOutput {
    files: Vec<DtsFileOut>,
}

#[derive(Deserialize, JsonSchema)]
struct LkParams {
    #[schemars(description = "Path to lk.img, lk partition dump, or bl2_ext bundle")]
    image: String,
    #[schemars(description = "Omit individual LCM command entries")]
    summary: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct LkPartOut {
    offset: usize,
    name: String,
    size: usize,
    load: u32,
}

#[derive(Serialize, JsonSchema)]
struct LkTableOut {
    offset: usize,
    owner: String,
    entry_count: usize,
    cmds: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct LkOutput {
    parts: Vec<LkPartOut>,
    tables: Vec<LkTableOut>,
}

#[derive(Deserialize, JsonSchema)]
struct BringupParams {
    #[schemars(description = "Path to extracted ikconfig")]
    ikconfig: String,
    #[schemars(description = "Optional path to boot.elf")]
    elf: Option<String>,
    #[schemars(description = "Include trace_android_vh*/rvh* hook names")]
    hooks: Option<bool>,
    #[schemars(description = "Optional kallsyms output file path")]
    out: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct BringupOutput {
    version: String,
    toolchain: String,
    lto: String,
    cfi: bool,
    module_sig_forced: bool,
    ksyms_trimmed: bool,
    vendor_hooks_total: usize,
    kallsyms_written: Option<String>,
    symbols_count: Option<usize>,
    hooks: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct DecryptParams {
    #[schemars(description = "Path to encrypted file")]
    file: String,
    #[schemars(description = "Hex key (optional; tries key-less schemes if omitted)")]
    key: Option<String>,
    #[schemars(description = "Hex IV (default 16 zero bytes)")]
    iv: Option<String>,
    #[schemars(description = "AES mode: cbc, ecb, ctr, cfb (default cbc)")]
    mode: Option<String>,
    #[schemars(description = "Vendor envelope: xenc or encry-mnn")]
    format: Option<String>,
    #[schemars(description = "Output file path (default <file>.dec)")]
    out: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct DecryptOutput {
    scheme: String,
    bytes_written: usize,
    out_path: String,
    confirmed: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct StringsParams {
    #[schemars(description = "Path to binary/ELF file")]
    elf: String,
    #[schemars(description = "Case-insensitive substring filter")]
    filter: Option<String>,
    #[schemars(description = "Minimum string length (default 6)")]
    min_len: Option<usize>,
    #[schemars(description = "Maximum number of strings to return")]
    limit: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct StringHitOut {
    offset: usize,
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct StringsOutput {
    hits: Vec<StringHitOut>,
}

#[derive(Deserialize, JsonSchema)]
struct HuntParams {
    #[schemars(description = "AArch64 ELF paths to analyze")]
    elfs: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct CipherSiteOut {
    vaddr: String,
    cipher: String,
    mode: String,
    bits: u16,
    key_src: String,
    key_hex: String,
    iv_hex: String,
    leads: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct HuntFileOut {
    path: String,
    sites: Vec<CipherSiteOut>,
}

#[derive(Serialize, JsonSchema)]
struct HuntOutput {
    files: Vec<HuntFileOut>,
}

#[derive(Deserialize, JsonSchema)]
struct PanelParams {
    #[schemars(description = "Path to panel .ko module")]
    ko: String,
    #[schemars(description = "Function name to trace (omit to list panel functions)")]
    func: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct PanelFuncOut {
    name: String,
    dsi: usize,
    steps: usize,
}

#[derive(Serialize, JsonSchema)]
struct PanelStepOut {
    offset: String,
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct PanelOutput {
    functions: Vec<PanelFuncOut>,
    steps: Vec<PanelStepOut>,
}

#[derive(Clone)]
pub struct FreyaMcp {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl FreyaMcp {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "freya_scan",
        description = "Walk a firmware dump, classify files, and flag encrypted blobs and ELFs"
    )]
    async fn scan(
        &self,
        Parameters(p): Parameters<ScanParams>,
    ) -> Result<Json<ScanOutput>, String> {
        let out = tokio::task::spawn_blocking(move || {
            let mut records = scan::scan(&p.dump, p.min_size.unwrap_or(64));
            let total_files = records.len();
            let encrypted_count = records.iter().filter(|r| r.encrypted).count();
            let elf_count = records.iter().filter(|r| r.label == "elf").count();
            if p.encrypted_only.unwrap_or(false) {
                records.retain(|r| r.encrypted);
            }
            records.sort_by(|a, b| {
                (!a.encrypted).cmp(&!b.encrypted).then_with(|| {
                    b.entropy
                        .partial_cmp(&a.entropy)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            });
            if let Some(lim) = p.limit {
                records.truncate(lim);
            }
            ScanOutput {
                total_files,
                encrypted_count,
                elf_count,
                records: records
                    .into_iter()
                    .map(|r| ScanRecordOut {
                        path: r.path,
                        label: r.label.to_owned(),
                        size: r.size,
                        entropy: r.entropy,
                        encrypted: r.encrypted,
                        note: r.note.to_owned(),
                    })
                    .collect(),
            }
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_ident",
        description = "Identify file types and encryption likelihood for one or more blobs"
    )]
    async fn ident(
        &self,
        Parameters(p): Parameters<IdentParams>,
    ) -> Result<Json<IdentOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<IdentOutput, String> {
            let mut items = Vec::with_capacity(p.files.len());
            for path in p.files {
                let fh = File::open(&path).map_err(|e| format!("{path}: {e}"))?;
                let mut buf = Vec::with_capacity(1 << 16);
                fh.take(1 << 16)
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("{path}: {e}"))?;
                let info = ident::classify(&buf, &path);
                items.push(IdentItemOut {
                    path,
                    label: info.label.to_owned(),
                    likely_encrypted: info.likely_encrypted(),
                    entropy: info.entropy,
                    size: info.size,
                    note: info.note.to_owned(),
                });
            }
            Ok(IdentOutput { items })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_info",
        description = "Summarize device identity properties across dump partitions"
    )]
    async fn info(
        &self,
        Parameters(p): Parameters<InfoParams>,
    ) -> Result<Json<InfoOutput>, String> {
        let out = tokio::task::spawn_blocking(move || {
            let parts = info::partitions(&p.dump);
            let rows = info::table(&parts, info::KEYS)
                .into_iter()
                .map(|(k, vals)| InfoRowOut {
                    key: k.to_owned(),
                    values: vals
                        .into_iter()
                        .map(|(part, val)| (part.to_owned(), val.to_owned()))
                        .collect(),
                })
                .collect();
            InfoOutput { rows }
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_mods",
        description = "Inventory kernel modules (.ko) from .modinfo sections"
    )]
    async fn mods(
        &self,
        Parameters(p): Parameters<ModsParams>,
    ) -> Result<Json<ModsOutput>, String> {
        let out = tokio::task::spawn_blocking(move || {
            let fw_only = p.fw.unwrap_or(false);
            let mut modules: Vec<ModOut> = mods::scan(&p.dir)
                .into_iter()
                .filter(|m| !fw_only || !m.firmware.is_empty())
                .map(|m| ModOut {
                    name: m.name,
                    description: m.description,
                    vermagic: m.vermagic,
                    compats: m.compats,
                    firmware: m.firmware,
                    depends: if fw_only { Vec::new() } else { m.depends },
                })
                .collect();
            let total = modules.len();
            if let Some(lim) = p.limit {
                modules.truncate(lim);
            }
            ModsOutput { total, modules }
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_hals",
        description = "List vendor HALs from VINTF manifests and the init binaries serving them"
    )]
    async fn hals(
        &self,
        Parameters(p): Parameters<HalsParams>,
    ) -> Result<Json<HalsOutput>, String> {
        let out = tokio::task::spawn_blocking(move || {
            let svcs = hals::services(&p.dump);
            let list = hals::manifests(&p.dump)
                .into_iter()
                .map(|h| {
                    let (served, exact) = hals::serving(&h, &svcs);
                    let binaries: BTreeSet<String> =
                        served.into_iter().map(|s| s.binary.clone()).collect();
                    HalOut {
                        fmt: h.fmt,
                        name: h.name,
                        versions: h.versions,
                        instances: h.instances,
                        exact,
                        binaries: binaries.into_iter().collect(),
                    }
                })
                .collect();
            HalsOutput { hals: list }
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_blobs",
        description = "Compute vendor blob closure over ELF DT_NEEDED dependencies"
    )]
    async fn blobs(
        &self,
        Parameters(p): Parameters<BlobsParams>,
    ) -> Result<Json<BlobsOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<BlobsOutput, String> {
            if p.all.unwrap_or(false) {
                let (groups, unserved) = blobs::hal_groups(&p.dump);
                let (secs, shared, c) = blobs::sections(&p.dump, &groups);
                return Ok(BlobsOutput {
                    sections: secs
                        .into_iter()
                        .map(|(title, files)| BlobSectionOut { title, files })
                        .collect(),
                    shared,
                    blobs: c.blobs,
                    system: c.system.into_iter().collect(),
                    missing: c.missing,
                    unserved,
                });
            }
            let mut roots = p.roots.unwrap_or_default();
            if let Some(ref hal_filter) = p.hal {
                let svcs = hals::services(&p.dump);
                for h in hals::manifests(&p.dump) {
                    if h.name.contains(hal_filter.as_str()) {
                        for s in hals::serving(&h, &svcs).0 {
                            roots.push(s.binary.trim_start_matches('/').to_owned());
                        }
                    }
                }
            }
            if roots.is_empty() {
                return Err("give dump-relative ELF paths, hal, or all=true".to_owned());
            }
            let c = blobs::closure(&p.dump, &roots, None);
            Ok(BlobsOutput {
                sections: Vec::new(),
                shared: Vec::new(),
                blobs: c.blobs,
                system: c.system.into_iter().collect(),
                missing: c.missing,
                unserved: Vec::new(),
            })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_dts",
        description = "Decompile DTBs and inventory device-tree compatible strings"
    )]
    async fn dts(&self, Parameters(p): Parameters<DtsParams>) -> Result<Json<DtsOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<DtsOutput, String> {
            let bound = match p.linux {
                Some(ref tree) => Some(dts::mainline_compatibles(tree)?),
                None => None,
            };
            let drivers = p.mods.as_deref().map(|d| mods::by_compat(&mods::scan(d)));
            let need_compat = p.compat.unwrap_or(false) || bound.is_some() || drivers.is_some();

            let mut files = Vec::with_capacity(p.files.len());
            for path in p.files {
                let dts_path = if path.ends_with(".dtb") {
                    dts::decompile(&path)?
                } else {
                    path.clone()
                };
                let compatibles = if need_compat {
                    dts::compatibles(&dts_path)
                        .into_iter()
                        .map(|c| DtsCompatOut {
                            bound: bound.as_ref().map(|b| b.contains(&c.string)),
                            drivers: drivers
                                .as_ref()
                                .and_then(|d| d.get(&c.string).cloned())
                                .unwrap_or_default(),
                            string: c.string,
                            count: c.count,
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                files.push(DtsFileOut {
                    input: path,
                    dts_path,
                    compatibles,
                });
            }
            Ok(DtsOutput { files })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_lk",
        description = "Inspect MediaTek LK/bl2_ext packed images and LCM_setting_table panel init tables"
    )]
    async fn lk(&self, Parameters(p): Parameters<LkParams>) -> Result<Json<LkOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<LkOutput, String> {
            let data = fs::read(&p.image).map_err(|e| format!("{}: {e}", p.image))?;
            let ps = lk::parts(&data);
            let summary = p.summary.unwrap_or(false);
            let tables = lk::lcm_tables(&data, 8)
                .into_iter()
                .map(|t| LkTableOut {
                    offset: t.offset,
                    owner: lk::owner(&ps, t.offset).to_owned(),
                    entry_count: t.cmds.len(),
                    cmds: if summary {
                        Vec::new()
                    } else {
                        t.cmds.into_iter().map(|c| c.to_string()).collect()
                    },
                })
                .collect();
            let parts = ps
                .into_iter()
                .map(|part| LkPartOut {
                    offset: part.offset,
                    name: part.name,
                    size: part.size,
                    load: part.load,
                })
                .collect();
            Ok(LkOutput { parts, tables })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_bringup",
        description = "Analyze kernel ikconfig and optional boot.elf symtab for GKI bringup"
    )]
    async fn bringup(
        &self,
        Parameters(p): Parameters<BringupParams>,
    ) -> Result<Json<BringupOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<BringupOutput, String> {
            let rpt = bringup::report(&p.ikconfig, p.elf.as_deref())
                .map_err(|e| format!("{}: {e}", p.ikconfig))?;
            let mut kallsyms_written = None;
            let mut symbols_count = None;
            let mut hooks = Vec::new();
            if let Some(ref elf_path) = p.elf {
                let syms = bringup::symbols(elf_path);
                let out_path = p.out.unwrap_or_else(|| format!("{elf_path}.kallsyms"));
                let n = bringup::write_kallsyms(&syms, &out_path)
                    .map_err(|e| format!("{out_path}: {e}"))?;
                kallsyms_written = Some(out_path);
                symbols_count = Some(n);
                if p.hooks.unwrap_or(false) {
                    hooks = bringup::vendor_hooks(&syms);
                }
            }
            Ok(BringupOutput {
                version: rpt.version,
                toolchain: rpt.toolchain,
                lto: rpt.lto.to_owned(),
                cfi: rpt.cfi,
                module_sig_forced: rpt.module_sig_forced,
                ksyms_trimmed: rpt.ksyms_trimmed,
                vendor_hooks_total: rpt.vendor_hooks_total,
                kallsyms_written,
                symbols_count,
                hooks,
            })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_decrypt",
        description = "Decrypt a firmware blob using AES/XOR or Transsion envelopes (xenc, encry-mnn)"
    )]
    async fn decrypt(
        &self,
        Parameters(p): Parameters<DecryptParams>,
    ) -> Result<Json<DecryptOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<DecryptOutput, String> {
            let blob = fs::read(&p.file).map_err(|e| format!("{}: {e}", p.file))?;
            let key = match p.key {
                Some(ref h) => Some(decrypt::decode_hex(h)?),
                None => None,
            };
            let iv = match p.iv {
                Some(ref h) => decrypt::decode_hex(h)?,
                None => vec![0u8; 16],
            };
            let mode = p.mode.unwrap_or_else(|| "cbc".to_owned());

            let res = if let Some(ref k) = key {
                match p.format.as_deref() {
                    Some("xenc") => decrypt::xenc(&blob, k, &iv)?,
                    Some("encry-mnn") => decrypt::encry_mnn(&blob, k, &mode, &iv)?,
                    Some(other) => return Err(format!("unknown format: {other}")),
                    None => {
                        let plain = decrypt::aes_decrypt(&blob, k, &mode, &iv)?;
                        let confirmed = verify::sniff(&plain);
                        decrypt::DecResult {
                            data: plain,
                            scheme: format!("aes-{}-{mode}", k.len() * 8),
                            confirmed,
                        }
                    }
                }
            } else {
                let mut results = decrypt::try_all(&blob, None);
                if results.is_empty() {
                    return Err("no scheme produced recognisable plaintext".to_owned());
                }
                results.remove(0)
            };

            let out_path = p.out.unwrap_or_else(|| format!("{}.dec", p.file));
            fs::write(&out_path, &res.data).map_err(|e| format!("{out_path}: {e}"))?;
            Ok(DecryptOutput {
                scheme: res.scheme,
                bytes_written: res.data.len(),
                out_path,
                confirmed: res.confirmed.map(str::to_owned),
            })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_strings",
        description = "Extract filtered ASCII strings with file offsets from a binary or ELF"
    )]
    async fn strings(
        &self,
        Parameters(p): Parameters<StringsParams>,
    ) -> Result<Json<StringsOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<StringsOutput, String> {
            let data = fs::read(&p.elf).map_err(|e| format!("{}: {e}", p.elf))?;
            let filter = p.filter.unwrap_or_default();
            let needle = filter.as_bytes();
            let min_len = p.min_len.unwrap_or(6).max(1);
            let limit = p.limit.unwrap_or(usize::MAX);
            let mut hits = Vec::new();
            for (off, len) in native::strings(&data, min_len) {
                let slice = &data[off..off + len];
                if strings::contains_ignore_ascii_case(slice, needle)
                    && let Ok(s) = std::str::from_utf8(slice)
                {
                    hits.push(StringHitOut {
                        offset: off,
                        text: s.to_owned(),
                    });
                    if hits.len() >= limit {
                        break;
                    }
                }
            }
            Ok(StringsOutput { hits })
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_hunt",
        description = "Static AArch64 ELF analysis for BoringSSL EVP cipher-init sites and static keys"
    )]
    async fn hunt(
        &self,
        Parameters(p): Parameters<HuntParams>,
    ) -> Result<Json<HuntOutput>, String> {
        let out = tokio::task::spawn_blocking(move || {
            let files = p
                .elfs
                .into_iter()
                .map(|path| {
                    let sites = hunt::analyze(&path)
                        .into_iter()
                        .map(|s| CipherSiteOut {
                            vaddr: format!("{:#x}", s.vaddr),
                            cipher: s.cipher,
                            mode: s.mode.to_owned(),
                            bits: s.bits,
                            key_src: s.key_src.to_owned(),
                            key_hex: hex_lower(&s.key),
                            iv_hex: hex_lower(&s.iv),
                            leads: s.leads,
                        })
                        .collect();
                    HuntFileOut { path, sites }
                })
                .collect();
            HuntOutput { files }
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(Json(out))
    }

    #[tool(
        name = "freya_panel",
        description = "List panel .ko functions or trace DSI, GPIO, I2C, and delay calls in a function"
    )]
    async fn panel(
        &self,
        Parameters(p): Parameters<PanelParams>,
    ) -> Result<Json<PanelOutput>, String> {
        let out = tokio::task::spawn_blocking(move || -> Result<PanelOutput, String> {
            if let Some(func) = p.func {
                let steps = panel::trace(&p.ko, &func)?
                    .into_iter()
                    .map(|s| PanelStepOut {
                        offset: format!("{:#06x}", s.offset),
                        text: s.text,
                    })
                    .collect();
                Ok(PanelOutput {
                    functions: Vec::new(),
                    steps,
                })
            } else {
                let functions = panel::functions(&p.ko)?
                    .into_iter()
                    .map(|(name, dsi, steps)| PanelFuncOut { name, dsi, steps })
                    .collect();
                Ok(PanelOutput {
                    functions,
                    steps: Vec::new(),
                })
            }
        })
        .await
        .map_err(|e| e.to_string())??;
        Ok(Json(out))
    }
}

#[tool_handler]
impl ServerHandler for FreyaMcp {}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

pub fn run() -> ExitCode {
    let rt = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("freya mcp: failed to start runtime: {e}");
            return ExitCode::from(1);
        }
    };
    rt.block_on(async {
        let service = match FreyaMcp::new().serve(stdio()).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("freya mcp: {e}");
                return ExitCode::from(1);
            }
        };
        if let Err(e) = service.waiting().await {
            eprintln!("freya mcp: {e}");
            return ExitCode::from(1);
        }
        ExitCode::SUCCESS
    })
}
