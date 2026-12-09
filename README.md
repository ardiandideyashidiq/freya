# freya

[![commits](https://img.shields.io/github/commit-activity/t/ardiandideyashidiq/freya?style=flat-square&label=commits&color=000)](https://github.com/ardiandideyashidiq/freya/commits/main)
[![contributors](https://img.shields.io/github/contributors/ardiandideyashidiq/freya?style=flat-square&color=000)](CONTRIBUTING.md)
[![license](https://img.shields.io/github/license/ardiandideyashidiq/freya?style=flat-square&color=000)](LICENSE)

Fast, standalone Rust RE toolkit and local MCP server for Transsion (itel / Tecno / Infinix) and MediaTek firmware dumps. Inspect partitions, vendor HALs, `DT_NEEDED` blob closures, kernel modules, device trees, LK panel tables, and encrypted vendor assets — from your terminal or directly from an AI coding agent.

![Figure 1](docs/overview.svg)

## Install

Downloads the prebuilt binary and auto-configures MCP for supported local coding agents (`claude-code`, `claude-desktop`, `cursor`, `windsurf`, `gemini`, `opencode`):

**Linux (`x86_64` / `aarch64`)**
```sh
curl -fsSL https://raw.githubusercontent.com/ardiandideyashidiq/freya/main/install.sh | sh
```

**Windows (PowerShell)**
```powershell
irm https://raw.githubusercontent.com/ardiandideyashidiq/freya/main/install.ps1 | iex
```

**From source (Rust)**
```sh
cargo build --release --manifest-path rust/app/Cargo.toml
./rust/app/target/release/freya setup
```

**Python reference (`uv`)**
```sh
uv tool install git+https://github.com/ardiandideyashidiq/freya
```

## Quick Start

```sh
freya info dump                                   # device identity across partitions
freya hals dump                                   # vendor HALs and serving binaries
freya mods dump --fw                              # kernel modules + firmware requests
freya dts dump/dtbo/*.dtb --linux ~/linux --mods dump
freya scan dump --encrypted-only                  # find encrypted vendor blobs
freya blobs dump --hal fingerprint                # proprietary-files.txt closure
```

## Agent-Native MCP

Run `freya setup` to register `freya mcp` (stdio JSON-RPC, 13 structured tools) in your local coding agents, or preview changes first with `freya setup --dry-run`. Everything runs 100% locally on your own dump.

## Documentation (5W1H Guides)

| Guide | What it covers |
| --- | --- |
| [Getting Started](docs/getting-started.md) | What `freya` does, who it's for, installation, and your first hour on a dump |
| [Command Reference](docs/commands.md) | All 13 subcommands with 5W1H explanations, flags, and examples |
| [MCP & Coding Agents](docs/mcp-and-agents.md) | Auto-setup, supported agents, and all 13 structured MCP tools |

## Contributors

<a href="CONTRIBUTING.md"><img src="docs/contributors.svg" alt="contributors"/></a>

Patches for any Transsion or MediaTek device are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Firmware dumps and keys never belong in this repo.
