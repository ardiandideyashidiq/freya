# Migration Map: freya

**Goal**: Standalone pure-Rust CLI binary (`freya`) matching the Python CLI across all 13 subcommands on Linux x86_64, Linux aarch64, and Windows, with the Python original kept as reference until cutover.

**Status**: Lifted to standalone pure-Rust `freya` binary (0% fallback; `original.rs` removed).

## ADR Index
See [DECISIONS.md](DECISIONS.md):
- ADR-001: Shape & Native Core
- ADR-002: Scope
- ADR-003: Equivalence Bar
- ADR-004: External Dependencies
- ADR-005: Targets & Toolchain
- ADR-006: Checkpoints & Cutover
- ADR-007: Clean Rust error messages instead of Python tracebacks
- ADR-008: Clean empty output for huge `strings --min-len` values

## Research
- `capstone`: done -> [research/capstone.md](research/capstone.md)
- `pycryptodome`: done -> [research/pycryptodome.md](research/pycryptodome.md)
- `pyelftools`: done -> [research/pyelftools.md](research/pyelftools.md)

## Units & Batches

### Batch 1
| Unit / Command | State | Notes |
| --- | --- | --- |
| Core / native (`native.py`, `native/*.c`, `verify.py`) | done (2026-12-09) | Pure Rust replacement for C hot loops; 4 unit tests passing |
| `ident` | done (2026-12-09) | Blob identification; 2 unit tests + replay passing |
| `scan` | done (2026-12-09) | Firmware dump mapping; replay passing |
| `info` | done (2026-12-09) | Device identity across partitions; 1 unit test + replay passing |

### Batch 2
| Unit / Command | State | Notes |
| --- | --- | --- |
| `mods` | done (2026-12-09) | Kernel module `.modinfo` inventory; 1 unit test + replay passing |
| `hals` | done (2026-12-09) | Vendor HALs and serving binaries; 1 unit test + replay passing |
| `blobs` | done (2026-12-09) | Vendor blob closure over `DT_NEEDED`; 1 unit test + replay passing |
| `dts` | done (2026-12-09) | DTB decompilation & `compatible` strings; 1 unit test + replay passing |

### Batch 3
| Unit / Command | State | Notes |
| --- | --- | --- |
| `lk` | done (2026-12-09) | MTK LK/bl2_ext images and panel init tables; 1 unit test passing |
| `bringup` | done (2026-12-09) | Kernel config + symtab for GKI bringup |
| `decrypt` | done (2026-12-09) | Blob decryption (RustCrypto AES + RC4); 1 unit test passing |
| `hunt` | done (2026-12-09) | Static crypto analysis of ELFs (`yaxpeax-arm` + `object`); 1 unit test passing |
| `strings` | done (2026-12-09) | Filtered ASCII strings of an ELF; replay passing |
| `panel` | done (2026-12-09) | Trace panel `.ko` function (`yaxpeax-arm` + `object`); 1 unit test passing |

## Open Questions
None.

## Out of Scope
- Dropping any of the 13 subcommands.
- Runtime `.so`/`.dll`/`.dylib` native plugin loading (absorbed into pure Rust per ADR-001).
