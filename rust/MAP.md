# Migration Map: freya

**Goal**: Standalone pure-Rust CLI binary (`freya`) matching the Python CLI across all 13 subcommands on Linux x86_64, Linux aarch64, and Windows, with the Python original kept as reference until cutover.

## ADR Index
See [DECISIONS.md](DECISIONS.md):
- ADR-001: Shape & Native Core
- ADR-002: Scope
- ADR-003: Equivalence Bar
- ADR-004: External Dependencies
- ADR-005: Targets & Toolchain
- ADR-006: Checkpoints & Cutover

## Research
- `capstone`: done -> [research/capstone.md](research/capstone.md)
- `pycryptodome`: done -> [research/pycryptodome.md](research/pycryptodome.md)
- `pyelftools`: done -> [research/pyelftools.md](research/pyelftools.md)

## Units & Batches

### Batch 1
| Unit / Command | State | Notes |
| --- | --- | --- |
| Core / native (`native.py`, `native/*.c`, `verify.py`) | open | Pure Rust replacement for C hot loops |
| `ident` | open | Blob identification |
| `scan` | open | Firmware dump mapping |
| `info` | open | Device identity across partitions |

### Batch 2
| Unit / Command | State | Notes |
| --- | --- | --- |
| `mods` | open | Kernel module `.modinfo` inventory |
| `hals` | open | Vendor HALs and serving binaries |
| `blobs` | open | Vendor blob closure over `DT_NEEDED` |
| `dts` | open | DTB decompilation & `compatible` strings |

### Batch 3
| Unit / Command | State | Notes |
| --- | --- | --- |
| `lk` | open | MTK LK/bl2_ext images and panel init tables |
| `bringup` | open | Kernel config + symtab for GKI bringup |
| `decrypt` | open | Blob decryption (`pycryptodome` -> RustCrypto) |
| `hunt` | open | Static crypto analysis of ELFs |
| `strings` | open | Filtered ASCII strings of an ELF |
| `panel` | open | Trace panel `.ko` function (`capstone` -> Rust) |

## Open Questions
None.

## Out of Scope
- Dropping any of the 13 subcommands.
- Runtime `.so`/`.dll`/`.dylib` native plugin loading (absorbed into pure Rust per ADR-001).
