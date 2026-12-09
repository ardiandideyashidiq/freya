# Getting Started with `freya`

## What is `freya`?
`freya` is a standalone Rust CLI and local Model Context Protocol (MCP) server for inspecting extracted Android firmware dumps — built with Transsion (`itel`, `Tecno`, `Infinix`) and MediaTek devices in mind, without hardcoding any single model.

## Why does it exist?
Stock firmware dumps are noisy: thousands of `.ko` modules, `.so` libraries, VINTF XML manifests, `.rc` init scripts, device-tree blobs, and vendor-encrypted assets. `freya` replaces ad-hoc `grep`/`strings`/`readelf` one-liners with fast, repeatable subcommands and structured JSON outputs for both humans and coding agents.

## Who is it for?
- **ROM porters & device-tree maintainers** building `proprietary-files.txt`, mapping VINTF HALs, and checking DT `compatible` strings against mainline Linux.
- **Kernel & display bringup engineers** extracting `ikconfig` flags, `.symtab` (`kallsyms`), and MediaTek LK / `.ko` panel init sequences.
- **Reverse engineers** triaging encrypted vendor blobs (`.xenc`, `_encry.mnn`), BoringSSL `EVP_*` call sites, and ELF strings.

## Where does it run?
100% locally on your machine:
- **Linux `x86_64`** and **Linux `aarch64`**
- **Windows `x86_64`**

No cloud service, no Python runtime, and no C compiler are required when using the prebuilt binary. (The original Python prototype remains in `freya/` as reference.)

## When do you use it?
Right after cloning or extracting a stock firmware dump into a local directory (e.g. `dump/`).

![Porting workflow](porting.svg)

## How to install & run

### 1. Install the binary
- **Linux**:
  ```sh
  curl -fsSL https://raw.githubusercontent.com/ardiandideyashidiq/freya/main/install.sh | sh
  ```
- **Windows (PowerShell)**:
  ```powershell
  irm https://raw.githubusercontent.com/ardiandideyashidiq/freya/main/install.ps1 | iex
  ```
- **Build from source**:
  ```sh
  cargo build --release --manifest-path rust/app/Cargo.toml
  ./rust/app/target/release/freya setup
  ```

### 2. First hour on a new dump
```sh
freya info dump                                   # 1. Compare SDK/VNDK/board props per partition
freya hals dump                                   # 2. Match VINTF HALs to init service binaries
freya mods dump --fw                              # 3. Inspect .ko modules, compatibles, firmware
freya dts dump/dtbo/*.dtb --linux ~/linux --mods dump
freya scan dump --encrypted-only                  # 4. Find high-entropy / vendor-encrypted blobs
freya blobs dump --hal fingerprint                # 5. Compute DT_NEEDED closure for proprietary-files.txt
```

Next: see the [Command Reference](commands.md) for all 13 commands or [MCP & Coding Agents](mcp-and-agents.md) to use `freya` from Claude, Cursor, Gemini, Windsurf, or OpenCode.
