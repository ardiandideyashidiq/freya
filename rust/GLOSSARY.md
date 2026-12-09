# Glossary

Domain terms from `freya` mapped to their meaning and planned Rust names.

| Term | Meaning | Rust module / type / fn |
| --- | --- | --- |
| `dump` | Extracted Android firmware dump directory (partitions, images, `bootRE/`) | TBD |
| `LK` / `bl2_ext` | MediaTek Little Kernel bootloader / second-stage extension image | `lk` |
| `DTB` / `DTS` | Flattened Device Tree Blob (`.dtb`) / Device Tree Source (`.dts`) and `compatible` strings | `dts` |
| `HAL` | Android Hardware Abstraction Layer service and serving binary | `hals` |
| `DT_NEEDED` | ELF dynamic section shared library dependency entry | `blobs` |
| `.modinfo` | Linux kernel module (`.ko`) metadata section (depends, vermagic, firmware) | `mods` |
| `ikconfig` | Extracted kernel `.config` (`CONFIG_*` options) | `bringup` |
| `kallsyms` | Kernel symbol table (often compressed in `boot.elf` / `Image.gz`) | `bringup` |
| `DSI` panel init table | Display Serial Interface initialization command sequence in LK or panel `.ko` | `lk`, `panel` |
| `native` fast core | Optional C accelerator (`native/*.c`) for entropy, XOR, search, ELF, DT, LK | Absorbed into pure Rust core |
