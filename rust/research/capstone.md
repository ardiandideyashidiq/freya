# Research: `capstone` -> Rust AArch64 Disassembly

## How `freya` uses `capstone`
`freya` imports `Cs, CS_ARCH_ARM64, CS_MODE_LITTLE_ENDIAN` in two places:
1. `freya/panel.py` (`_trace`, lines 111-141):
   - Disassembles `.ko` function bytes starting at `sym["st_value"]`.
   - Uses only `ins.address`, `ins.mnemonic`, and `ins.op_str` (split on `,`).
   - Tracks `mov` (imm, `wzr`/`xzr`, register-to-register), `movk` (with `lsl #shift`), `add` (with `#imm`), `KEEP` mnemonics (`str`, `stp`, `strb`, `strh`, `stur`, `cmp`, `cmn`, `tst`, `tbz`, `tbnz`, `cbz`, `cbnz`, `b`, `ret`, `nop`), and relocation-annotated instructions.
2. `freya/hunt.py` (`analyze` / `_resolve`, lines 113-161):
   - `md.detail = False`; disassembles a 36-instruction window (`_WINDOW = 36`) before an `EVP_*Init_ex` `bl` call.
   - Uses `ins.address`, `ins.mnemonic`, and `ins.op_str` to match `adrp`, `add` (`ops[0] == ops[1]`), `bl`, `mov`, and `add sp`.

## Rust Crate Options
1. **`yaxpeax-arm`** (pure Rust, `yaxpeax-arm::armv8::a64::InstDecoder`):
   - **Pros**: 100% pure Rust (zero C build, trivial cross-compilation to Linux `x86_64`, Linux `aarch64`, and Windows `x86_64-pc-windows-{msvc,gnu}`). Decodes 32-bit A64 words directly without allocating per instruction.
   - **Cons**: Formatting/mnemonic aliases may differ slightly from Capstone (e.g., `mov` vs `orr`/`movz` alias), so if we match on `Opcode` + `Operand` enums directly (rather than parsing `op_str`), it's actually cleaner and less fragile.
2. **`bad64`** (Rust bindings to Binary Ninja's C/Rust-ported arm64 decoder):
   - **Note**: Upstream notes development shifted toward `exarmo-aarch64`; `yaxpeax-arm` is actively maintained in pure Rust.
3. **`capstone` crate (`capstone-rs` / `capstone-sys`)**:
   - **Pros**: Identical mnemonics/operand strings to Python `capstone`.
   - **Cons**: Wraps C `capstone-sys`, requiring a C compiler/toolchain for every target (including Windows and `aarch64` cross-builds).

## Recommendation
Use **`yaxpeax-arm`** (`armv8::a64::InstDecoder::default()`) and inspect decoded `Instruction` structs directly (opcode + operands) rather than string-splitting `op_str`.

## Semantic Traps
- **Capstone aliases**: Capstone prints `mov x0, #0` for `movz x0, #0` and `mov x0, x1` for `orr x0, xzr, x1`. `yaxpeax-arm` may represent these as `MOVZ`/`ORR` in its AST; we must handle both the canonical opcode and alias forms so `_trace` and `_resolve` behave identically.
- **`adrp` immediate**: Capstone's `op_str` for `adrp` already includes the PC-relative page address (`#0x...`), whereas raw instruction decoding yields the signed 21-bit page offset relative to `ins.address & !0xfff`. We must compute `(ins.address & !0xfff).wrapping_add(imm_offset)` explicitly.
- **Invalid/data words**: Both `panel.py` and `hunt.py` iterate over `md.disasm(...)` which stops on invalid instruction bytes; in `yaxpeax-arm`, handle `decode` errors cleanly (stop or skip per Capstone's behavior in that loop).

## Sources
- `freya/panel.py`, `freya/hunt.py`
- `yaxpeax-arm` documentation: https://docs.rs/yaxpeax-arm/latest/yaxpeax_arm/
- `bad64` documentation: https://docs.rs/bad64/latest/bad64/
