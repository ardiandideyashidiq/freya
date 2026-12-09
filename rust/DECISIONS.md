# Architecture Decision Records

## ADR-001: Shape & Native Core
Status: accepted (2026-12-09)
Context: `freya` is a Python CLI (`freya/__main__.py`, `freya/cli.py`) with an optional C accelerator (`native/*.c`, built into `native/fast.{so,dll,dylib}`) and a pure-Python fallback.
Decision: Port `freya` as a single standalone Rust CLI binary (`freya`, using `clap`), absorbing all `native/*.c` hot loops directly into pure Rust.
Consequences: No runtime `.so`/`.dll`/`.dylib` build or C compiler is required for end users. `native/*.c` and `freya/` remain in place as reference until final cutover.

## ADR-002: Scope
Status: accepted (2026-12-09)
Context: `freya/cli.py` exposes 13 subcommands (`scan`, `ident`, `hunt`, `strings`, `decrypt`, `bringup`, `dts`, `lk`, `panel`, `mods`, `hals`, `blobs`, `info`) with existing flags and options.
Decision: Port all 13 subcommands and all existing flags as-is; no subcommands or features are dropped.
Consequences: Full CLI parity with the Python original.

## ADR-003: Equivalence Bar
Status: accepted (2026-12-09)
Context: Users and scripts rely on `freya` stdout, JSON output, and exit codes.
Decision: Require byte-for-byte match on stdout, JSON output, and exit codes against `rust-anything app record` / `app replay`. Keep CLI error messages close. Normalize only nondeterministic noise in `rust/app-cases/` if `app record` surfaces any (never normalize in the port).
Consequences: Every unit and wired command must pass 100% `app replay`.

## ADR-004: External Dependencies
Status: accepted (2026-12-09)
Context: `requirements.txt` declares `pycryptodome>=3.20`, `pyelftools>=0.31`, and `capstone>=5.0`.
Decision: Research each dependency against primary sources into `rust/research/<topic>.md` before porting dependent modules, preferring pure-Rust crates that cross-compile cleanly to Linux x86_64, Linux aarch64, and Windows.
Consequences: No dependent module is ported until its research file is written and reviewed.

## ADR-005: Targets & Toolchain
Status: accepted (2026-12-09)
Context: `freya` users run on Linux (x86_64 and arm64) and Windows.
Decision: Target Linux `x86_64`, Linux `aarch64` (arm64), and Windows (`x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu`) on current stable Rust.
Consequences: Avoid platform-specific syscalls or C-only dependencies without cross-platform support.

## ADR-006: Checkpoints & Cutover
Status: accepted (2026-12-09)
Context: `rust-anything analyze` groups `freya/` into a single wave, but 13 subcommands are best wired and verified incrementally.
Decision: Port and wire subcommands in three batches:
- Batch 1: core/native + `ident`, `scan`, `info`
- Batch 2: `mods`, `hals`, `blobs`, `dts`
- Batch 3: `lk`, `bringup`, `decrypt`, `hunt`, `strings`, `panel`
Stop for user review after each batch. Keep the Python original in place as reference until final cutover is approved.
Consequences: The app stays runnable via `rust/app` at every step, with fallback rate decreasing batch by batch.

## ADR-007: Clean Rust error messages instead of Python tracebacks
Status: accepted (2026-12-09)
Context: Uncaught Python exceptions (such as `FileNotFoundError` in `ident` on a missing file) emit a multi-line Python traceback to `stderr` with exit code `1`.
Decision: Replace uncaught Python tracebacks with clean single-line Rust error messages (`freya <cmd>: <detail>`) while preserving the exact exit code (`1`), and normalize/update the affected `.stderr` expectations in `rust/app-cases/` with `[..]` for OS-specific error text.
Consequences: CLI users get clean diagnostics across Linux and Windows without reproducing Python stack frames.

## ADR-008: Clean empty output for huge `strings --min-len` values
Status: accepted (2026-12-09)
Context: Python's `re.compile(rb"[\x20-\x7e]{%d,}" % min_len)` raises `OverflowError` (exit code `1`) on huge values like `9007199254740993` or `9223372036854775807`, whereas Rust's linear scan cleanly returns 0 matches (exit code `0`).
Decision: Keep Rust's linear scan behavior (empty stdout, exit code `0`) and update `trap-024-strings` and `trap-028-strings` in `rust/app-cases/` accordingly.
Consequences: `freya strings` no longer crashes on large `--min-len` arguments.
