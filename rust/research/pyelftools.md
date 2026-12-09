# Research: `pyelftools` -> Rust `object`

## How `freya` uses `pyelftools`
`elftools` is imported in three modules (plus `freya/native.py` has pure-Python/C ELF helpers for `DT_NEEDED` and `.modinfo`):
1. `freya/bringup.py:53` (`symbols`):
   - Opens ELF, looks up `.symtab` section.
   - Iterates symbols: reads `st_value`, `sym.name`, `st_info.type` (`STT_FUNC` -> `"T"`, `STT_OBJECT` -> `"D"`, else `"?"`).
2. `freya/hunt.py:55` (`Elf`):
   - Reads machine arch (`AArch64` / `EM_AARCH64`).
   - Iterates `PT_LOAD` program headers (`p_vaddr`, `p_filesz`, `p_offset`) for virtual-address reads.
   - Iterates `.symtab` and `.dynsym` for defined symbols (`st_value != 0`, `st_shndx != SHN_UNDEF`).
   - Reads `.text` section (`sh_addr`, data).
3. `freya/panel.py:32-33` (`Ko`):
   - Reads `.symtab` (`STT_FUNC` with integer `st_shndx`, `st_value`, `st_size`).
   - Iterates `RELA` relocation sections (`sh_info` -> target section index, `r_offset`, `r_info_type` in `{275, 277, 282, 283}`, `r_info_sym`, `r_addend`).
   - Resolves section-relative relocations (`sym.name == ""` -> section name + `r_addend + st_value`).
   - Reads arbitrary section data by name or symbol (`SHT_NOBITS` returns empty bytes).

## Rust Crate Choice: `object`
Pure Rust (`object` crate, `read` feature, `object::read::elf`):
- **Cross-compilation**: 100% pure Rust, zero C dependencies, works on Linux `x86_64`, Linux `aarch64`, and Windows.
- **ELF coverage**:
  - `FileHeader64::<Endianness>` / `FileHeader32::<Endianness>` (or `ElfFile` high-level API) gives `PT_LOAD` segments (`program_headers`), sections (`sections`), `.symtab` (`SHT_SYMTAB`) and `.dynsym` (`SHT_DYNSYM`) symbol tables, `RelocationSections` / `Rela`, and dynamic entries (`PT_DYNAMIC` / `DT_NEEDED`).
  - Handles both 32-bit and 64-bit ELF and both little/big endianness cleanly.

## Semantic Traps
- **Section-relative relocations in `.ko` (`panel.py:49-51`)**: In Linux kernel `.ko` relocatable objects (`ET_REL`), `RELA` entries often reference a section symbol (`STT_SECTION`, empty name) rather than a named symbol; `panel.py` falls back to `(kind, sec_name, r_addend + sym["st_value"])`. In `object`, check `sym.name(...)` being empty and look up the section name via `sym.section_index(endian, shndx_list)`.
- **`SHT_NOBITS` (`.bss`)**: `object`'s `section.data()` may return an empty slice or error on `SHT_NOBITS`; check `sh_type == object::elf::SHT_NOBITS` first and return `&[]` to match `panel.py:72-73`.
- **Symbol alias deduplication (`hunt.py:85`)**: `defined_symbols` uses `out.setdefault(sym.name, st_value)` across `.symtab` then `.dynsym` (keeping first seen). Replicate that exact insertion order.

## Sources
- `freya/bringup.py`, `freya/hunt.py`, `freya/panel.py`
- `object` crate documentation: https://docs.rs/object/latest/object/read/elf/index.html
