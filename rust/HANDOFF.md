# Handoff: freya Rust Port

## Current State
- **Batch 1 complete** (core/native, `ident`, `scan`, `info`):
  - `cargo fmt --check` & `cargo clippy -- -D warnings`: clean.
  - `cargo test`: 7 passed.
  - `rust-anything app replay . --build rust/app/target/debug/app`: **60/60 cases passed**.
  - **Fallback rate**: **41.7% (25/60)** (down from 100.0%).
- **Next**: **Batch 2** (`mods`, `hals`, `blobs`, `dts`).

## Next Steps
1. Claim Batch 2 units in [MAP.md](MAP.md) (`mods`, `hals`, `blobs`, `dts`).
2. Run `rust-anything rules .` before writing Rust code.
3. Port Batch 2 units into [app/](app/), verify `cargo fmt`/`clippy`/`test`, and confirm `rust-anything app replay . --build rust/app/target/debug/app` passes 60/60 with a lower fallback rate.

## References
- Skill: `/home/rd/.agents/skills/rust-anything/whole-app.md`
- Plan & Claims: [MAP.md](MAP.md)
- Decisions: [DECISIONS.md](DECISIONS.md) (see ADR-007 on clean Rust error messages)
- Last Replay Report: [app-cases/replay-report.md](app-cases/replay-report.md)
