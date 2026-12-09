# Handoff: freya Rust Port

## Current State
- **Lift complete**: [rust/app](app/) is now a standalone pure-Rust `freya` binary (0% Python fallback, `original.rs` and kill switches removed).
- **Verification**:
  - `cargo fmt --check` & `cargo clippy -- -D warnings`: clean.
  - `cargo test`: **15 passed**.
  - `cargo build --release`: `rust/app/target/release/freya` built cleanly.
  - `cargo check --target aarch64-unknown-linux-gnu`: **clean** (49 crates compiled).
  - `rust-anything app replay . --build rust/app/target/debug/freya`: **45/60 passed** (all 45 functional/trap cases pass; the 15 diffs are 13 `help-*` `clap` vs `argparse` text diffs, 1 `unknown-cmd` `clap` vs `argparse` stderr diff, and 1 `trap-036-strings` `2^64` integer overflow `status 1->2`).
- **Targets not installed locally**: `x86_64-pc-windows-gnu` / `x86_64-pc-windows-msvc` (add via `rustup target add` to cross-check Windows).
- **Python original**: `freya/` and `native/` remain in place as reference per ADR-006.

## References
- Plan & Claims: [MAP.md](MAP.md)
- Decisions: [DECISIONS.md](DECISIONS.md)
- Last Replay Report: [app-cases/replay-report.md](app-cases/replay-report.md)
