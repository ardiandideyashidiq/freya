# SPDX-License-Identifier: MIT
"""
Kernel bringup extraction for closed-source Transsion/MTK GKI kernels.

symbols() pulls boot.elf's .symtab as a kallsyms replacement, config()
and report() read ikconfig for the build knobs that gate a vendor .ko.
see README for why boot.elf still has symbols when kallsyms does not.
"""
from __future__ import annotations

import re
from dataclasses import dataclass, field

# symtab st_info type maps to a kallsyms one-letter tag, close enough for
# grepping against a real /proc/kallsyms dump.
#   T/t  function, text section
#   D/d  data
#   B/b  bss
#   A    absolute


@dataclass
class Symbol:
    addr: int
    name: str
    kind: str   # "T" text, "D" data, "?" everything else


@dataclass
class ConfigReport:
    version: str
    toolchain: str
    module_sig_forced: bool     # CONFIG_MODULE_SIG_FORCE, unsigned .ko refused
    ksyms_trimmed: bool         # CONFIG_TRIM_UNUSED_KSYMS, export surface cut down
    lto: str                    # "none" | "thin" | "full"
    cfi: bool
    gki_hooks: bool             # trace_android_vh/rvh plumbing compiled in
    vendor_hooks_total: int     # filled by caller from symbols(), 0 if unset
    raw: dict[str, str] = field(default_factory=dict)

    def __str__(self) -> str:
        lto = f"LTO={self.lto}" if self.lto != "none" else "LTO=off"
        cfi = "CFI=on" if self.cfi else "CFI=off"
        sig = "forced" if self.module_sig_forced else "off"
        trim = "trimmed" if self.ksyms_trimmed else "full"
        return (f"Linux {self.version}  {self.toolchain}\n"
                f"  {lto}  {cfi}  module-sig={sig}  exported-ksyms={trim}\n"
                f"  vendor hooks (vh/rvh) compiled in {self.vendor_hooks_total}")


def symbols(elf_path: str) -> list[Symbol]:
    """
    Pull every named symbol out of boot.elf's .symtab.

    Fallback for devices where /proc/kallsyms is empty or address-scrambled.
    The symtab in the reconstructed ELF was never subject to kptr_restrict.
    It is link-time metadata, kptr_restrict only hides the runtime table.
    """
    from elftools.elf.elffile import ELFFile

    out: list[Symbol] = []
    with open(elf_path, "rb") as fh:
        e = ELFFile(fh)
        sec = e.get_section_by_name(".symtab")
        if sec is None:
            return out
        for sym in sec.iter_symbols():
            addr = sym["st_value"]
            if not addr or not sym.name:
                continue
            stt = sym["st_info"]["type"]
            if stt == "STT_FUNC":
                kind = "T"
            elif stt == "STT_OBJECT":
                kind = "D"
            else:
                kind = "?"
            out.append(Symbol(addr, sym.name, kind))
    out.sort(key=lambda s: s.addr)
    return out


def write_kallsyms(syms: list[Symbol], out_path: str) -> int:
    """Emit /proc/kallsyms compatible text, one '<addr> <type> <name>' per line."""
    with open(out_path, "w", encoding="ascii", errors="replace") as fh:
        for s in syms:
            fh.write(f"{s.addr:016x} {s.kind} {s.name}\n")
    return len(syms)


def vendor_hooks(syms: list[Symbol]) -> list[str]:
    """
    List every trace_android_vh_*/rvh_* hook compiled into this kernel.

    These are the only legal attach points for a closed vendor module
    under GKI. A vh hook runs in atomic context and must not sleep, an
    rvh hook may sleep. Grep this list before touching a code path and
    you know up front whether vendor code can block there at all. See
    AGENTS.md section 3.2 for the matching mining rule.
    """
    seen = {s.name for s in syms if s.name.startswith("trace_android_")}
    return sorted(seen)


_CFG = re.compile(r"^(CONFIG_[A-Z0-9_]+)=(.*)$")


def config(ikconfig_path: str) -> dict[str, str]:
    """Parse an extracted ikconfig (plain .config text) into a dict."""
    out: dict[str, str] = {}
    with open(ikconfig_path, "rb") as fh:
        data = fh.read()
    for line in data.decode("ascii", "replace").splitlines():
        m = _CFG.match(line.strip())
        if m:
            out[m.group(1)] = m.group(2)
    return out


def report(ikconfig_path: str, elf_path: str | None = None) -> ConfigReport:
    """Build the one-page bringup summary. toolchain, LTO/CFI, hook surface."""
    cfg = config(ikconfig_path)

    ver_line = ""
    with open(ikconfig_path, "rb") as fh:
        head = fh.read(4096).decode("ascii", "replace")
    m = re.search(r"Linux/\S+ ([\d.]+) Kernel Configuration", head)
    if m:
        ver_line = m.group(1)

    lto = "full" if cfg.get("CONFIG_LTO_CLANG_FULL") == "y" else \
          "thin" if cfg.get("CONFIG_LTO_CLANG_THIN") == "y" else "none"
    cfi = cfg.get("CONFIG_CFI_CLANG") == "y"
    module_sig_forced = cfg.get("CONFIG_MODULE_SIG_FORCE") == "y"
    ksyms_trimmed = cfg.get("CONFIG_TRIM_UNUSED_KSYMS") == "y"
    gki_hooks = "CONFIG_ANDROID_VENDOR_HOOKS" in cfg or \
                any(k.startswith("CONFIG_ANDROID_") for k in cfg)

    hook_count = 0
    if elf_path:
        hook_count = len(vendor_hooks(symbols(elf_path)))

    return ConfigReport(
        version=ver_line or "unknown",
        toolchain=cfg.get("CONFIG_CC_VERSION_TEXT", "unknown").strip('"'),
        module_sig_forced=module_sig_forced, ksyms_trimmed=ksyms_trimmed,
        lto=lto, cfi=cfi, gki_hooks=gki_hooks,
        vendor_hooks_total=hook_count, raw=cfg,
    )
