# MCP & Coding Agents (5W1H)

## What is `freya mcp`?
`freya mcp` turns `freya` into a local **Model Context Protocol (MCP)** server over `stdio` JSON-RPC, exposing all 13 firmware-analysis commands as typed tools with structured JSON outputs.

## Why use it instead of shell commands?
- **Structured JSON schemas**: Agents receive typed fields (`total_files`, `encrypted_count`, `compats`, `missing`, `sites`) instead of scraping human-formatted tables.
- **Context-safe**: Tools like `freya_scan`, `freya_mods`, and `freya_strings` accept `limit` so huge firmware dumps do not flood the agent's context window.
- **Zero-copy parity**: The MCP server calls the exact same Rust functions as the CLI.

## Who supports it?
`freya setup` auto-detects and configures:
- **Claude Code** (`~/.claude.json`)
- **Claude Desktop** (`claude_desktop_config.json`)
- **Cursor** (`~/.cursor/mcp.json`)
- **Windsurf** (`~/.codeium/windsurf/mcp_config.json`)
- **Gemini CLI** (`~/.gemini/settings.json`)
- **OpenCode** (`~/.config/opencode/opencode.json`)

## Where does my firmware data go?
**Nowhere.** `freya mcp` runs 100% locally over `stdin`/`stdout` on your machine. Only the structured tool responses returned to your coding agent leave `freya`.

## When should you run `freya setup`?
- Automatically during `install.sh` / `install.ps1` (skip with `FREYA_NO_SETUP=1`).
- Manually any time you install a new coding agent, move the binary, or want to remove the entry.

## How to configure & use it

### Automatic setup
```sh
freya setup --dry-run                 # preview what will be edited
freya setup                           # configure all detected agents
freya setup --agent cursor            # configure a specific agent
freya setup --uninstall               # remove freya from all detected agents
```

### Manual JSON configuration
For standard `mcpServers` hosts (Claude, Cursor, Windsurf, Gemini):
```json
{
  "mcpServers": {
    "freya": {
      "command": "/path/to/freya",
      "args": ["mcp"]
    }
  }
}
```

For OpenCode (`opencode.json`):
```json
{
  "mcp": {
    "freya": {
      "type": "local",
      "command": ["/path/to/freya", "mcp"],
      "enabled": true
    }
  }
}
```

### Available MCP Tools (13)

| Tool | Purpose | Key parameters |
| --- | --- | --- |
| `freya_info` | Partition `build.prop` comparison | `dump` |
| `freya_scan` | Classify files & flag encrypted blobs | `dump`, `min_size`, `encrypted_only`, `limit` |
| `freya_ident` | Identify specific blobs | `files` |
| `freya_hals` | VINTF HALs & serving binaries | `dump` |
| `freya_blobs` | `DT_NEEDED` vendor closure | `dump`, `roots`, `hal`, `all` |
| `freya_mods` | `.ko` `.modinfo` inventory | `dir`, `fw`, `limit` |
| `freya_dts` | DTB decompile & DT compatibles | `files`, `compat`, `linux`, `mods` |
| `freya_lk` | MTK LK headers & LCM tables | `image`, `summary` |
| `freya_panel` | Panel `.ko` DSI/GPIO/delay trace | `ko`, `func` |
| `freya_bringup` | `ikconfig` & `boot.elf` symtab/hooks | `ikconfig`, `elf`, `hooks`, `out` |
| `freya_hunt` | AArch64 `EVP_*` key-source analysis | `elfs` |
| `freya_strings` | Filtered ASCII strings with offsets | `elf`, `filter`, `min_len`, `limit` |
| `freya_decrypt` | Decrypt `.xenc` / `_encry.mnn` / AES / XOR | `file`, `key`, `iv`, `mode`, `format`, `out` |
