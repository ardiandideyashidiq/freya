# Command Reference (5W1H)

Every `freya` subcommand follows `freya <command> [options] <args>`. Use `--help` on any subcommand for a quick flag summary.

---

## 1. Dump & Device Identity

### `freya info <dump>`
- **What**: Builds a side-by-side table of `build.prop` / `default.prop` / `prop.default` keys across partitions.
- **Why**: Quickly spot SDK/VNDK mismatches (e.g., Android 13 `system` on Android 12 `vendor`), dynamic partitions, and A/B flags.
- **When**: First command to run on any new dump.
- **How**:
  ```sh
  freya info dump
  ```

### `freya scan <dump> [--min-size N] [--encrypted-only] [--json]`
- **What**: Walks a dump in parallel, classifies files by magic + Shannon entropy, and flags encrypted candidates and ELFs.
- **Why**: Pinpoint vendor-encrypted assets and the native libraries worth inspecting with `hunt`.
- **How**:
  ```sh
  freya scan dump --encrypted-only
  freya scan dump --json > scan.json
  ```

### `freya ident <file>...`
- **What**: Classifies one or more files using magic headers, Transsion extensions (`.xenc`, `_encry.mnn`, `.emnn`), and entropy.
- **Why**: Quick single-file triage without scanning the whole dump.
- **How**:
  ```sh
  freya ident dump/vendor/etc/config.xenc dump/boot.img
  ```

---

## 2. Vendor & ROM Porting

### `freya hals <dump>`
- **What**: Parses VINTF manifests (`vendor/etc/vintf/`, `odm/etc/vintf/`) and matches each HAL to init `.rc` services (`=` exact match, `~` name guess, space unserved).
- **Why**: Know which binary actually serves each HAL before extracting blobs.
- **How**:
  ```sh
  freya hals dump
  ```

### `freya blobs <dump> [roots...] [--hal NAME] [--all]`
- **What**: Computes the transitive `DT_NEEDED` closure over vendor/odm ELF libraries, separating system/VNDK libs and missing dependencies.
- **Why**: Generate clean `proprietary-files.txt` lists without missing `.so` dependencies at boot.
- **How**:
  ```sh
  freya blobs dump --hal fingerprint
  freya blobs dump --all > proprietary-files.txt
  ```

### `freya mods <dir> [--fw]`
- **What**: Scans `.ko` kernel modules in parallel and reads `.modinfo` (`vermagic`, `of:` compatibles, `firmware`, `depends`).
- **Why**: Inventory out-of-tree vendor modules and the firmware blobs they request.
- **How**:
  ```sh
  freya mods dump --fw
  ```

### `freya dts <dtb|dts>... [--compat] [--linux TREE] [--mods DIR]`
- **What**: Decompiles `.dtb` files (via `dtc` on `PATH`) and lists `compatible` strings, optionally tagging mainline Linux binding matches (`bound` vs `VENDOR`) and matching stock `.ko` drivers.
- **Why**: Identify which device-tree nodes have upstream drivers and which need vendor modules.
- **How**:
  ```sh
  freya dts dump/dtbo/*.dtb --linux ~/linux --mods dump
  ```

---

## 3. Kernel, Bootloader & Display

### `freya bringup <ikconfig> [boot.elf] [--hooks] [-o OUT]`
- **What**: Summarizes kernel `ikconfig` flags (`LTO`, `CFI`, `CONFIG_MODULE_SIG_FORCE`, `CONFIG_TRIM_UNUSED_KSYMS`) and, when `boot.elf` is given, exports `.symtab` as a `/proc/kallsyms`-compatible file and lists `trace_android_*` vendor hooks.
- **Why**: GKI devices often strip `/proc/kallsyms` at runtime while `boot.elf` retains `.symtab`.
- **How**:
  ```sh
  freya bringup dump/bootRE/ikconfig dump/bootRE/boot.elf --hooks
  ```

### `freya lk <lk.img> [--summary]`
- **What**: Scans MediaTek `lk.img` / `bl2_ext` images for `0x58881688` partition headers and `LCM_setting_table` panel init sequences.
- **Why**: Recover DSI panel init commands directly from stock bootloader images.
- **How**:
  ```sh
  freya lk dump/lk.img
  freya lk dump/lk.img --summary
  ```

![LCM setting table layout](lcm.svg)

### `freya panel <panel.ko> [func]`
- **What**: Disassembles AArch64 functions in a panel `.ko` module and traces `mipi_dsi_*` writes, `gpiod_*`, `regulator_*`, I2C writes, and delays.
- **Why**: Extract panel power-on/init sequences when the driver lives in a vendor `.ko` instead of LK.
- **How**:
  ```sh
  freya panel dump/vendor/lib/modules/panel.ko
  freya panel dump/vendor/lib/modules/panel.ko panel_init
  ```

---

## 4. Crypto & Binary Analysis

### `freya hunt <elf>...`
- **What**: Scans AArch64 ELFs for BoringSSL `EVP_DecryptInit_ex` / `EVP_EncryptInit_ex` / `EVP_CipherInit_ex` call sites and traces a 36-instruction window backwards to classify keys as `static`, `runtime`, or `indirect`.
- **Why**: Determine whether a vendor library embeds a static key/IV or derives it at runtime.
- **How**:
  ```sh
  freya hunt dump/vendor/lib64/libfoo.so
  ```

### `freya strings <elf> [-f PATTERN] [--min-len N]`
- **What**: Extracts printable ASCII runs with file offsets and optional case-insensitive filtering.
- **Why**: Fast, zero-allocation string search across large vendor binaries.
- **How**:
  ```sh
  freya strings dump/vendor/lib64/libfoo.so -f key --min-len 8
  ```

### `freya decrypt <file> [-k HEX_KEY] [--iv HEX_IV] [-m cbc|ecb|ctr|cfb] [-F xenc|encry-mnn] [-o OUT]`
- **What**: Decrypts blobs with a supplied key/IV (or tries key-less single-byte XOR fallback) and sniffs the output format (`xml`, `json`, `png`, `elf`, `mnn-model`, `text`).
- **Why**: Unwrap `.xenc` or `_encry.mnn` assets once you have recovered a key.
- **How**:
  ```sh
  freya decrypt model_encry.mnn -F encry-mnn -k 00112233445566778899aabbccddeeff
  ```
- **Exit codes**: `0` = plaintext confirmed, `2` = no scheme produced recognizable plaintext, `3` = decrypted but output format unconfirmed.
