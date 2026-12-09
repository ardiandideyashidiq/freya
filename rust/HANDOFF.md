# Handoff: freya Rust Port

## Current State
- **Batch 1 complete**: `core/native`, `core/verify`, `ident`, `scan`, `info`.
- **Batch 2 complete**: `mods`, `hals`, `blobs`, `dts` (plus `elf_section` and `elf_needed` in `core/native`).
  - `cargo fmt --check` & `cargo clippy -- -D warnings`: clean.
  - `cargo test`: 11 passed.
  - `rust-anything app replay . --build rust/app/target/debug/app`: **60/60 cases passed** (`Fallback rate: 41.7% (25/60)`).
- **Next**: **Batch 3** (`lk`, `bringup`, `decrypt`, `hunt`, `strings`, `panel`).

## Next Steps
1. Claim Batch 3 units in [MAP.md](MAP.md).
2. Read `rust/research/{capstone,pycryptodome,pyelftools}.md` before porting `decrypt`, `bringup`, `hunt`, and `panel`.
3. Port Batch 3 units into [app/](app/), verify `cargo fmt`/`clippy`/`test`, and confirm `rust-anything app replay . --build rust/app/target/debug/app` passes 60/60.

## References
- Skill: `/home/rd/.agents/skills/rust-anything/whole-app.md`
- Plan & Claims: [MAP.md](MAP.md)
- Decisions: [DECISIONS.md](DECISIONS.md)
- Last Replay Report: [app-cases/replay-report.md](app-cases/replay-report.md)
