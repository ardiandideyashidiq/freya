# freya

RE toolkit for Transsion (itel / Tecno / Infinix) firmware dumps, built for
your own device and your own dump. Two jobs.

```
                      YOUR DUMP
                          |
        +-----------------+-----------------+
        |                                   |
   KERNEL LAYER                        ASSET LAYER
   no public source                    AES-wrapped vendor
   for Transsion GKI                   blobs (.xenc, mnn)
        |                                   |
   bootRE/boot.elf  ---+               vendor/lib64/*.so
   bootRE/ikconfig  ---|                     |
        |              |               hunt.analyze()
   freya bringup        |              finds EVP call site,
   kallsyms + build      |             names cipher, pins
   config report          |            down key origin
        |              |                     |
        +------ module-sig / ksym      static / runtime / indirect
                trim / hook surface           |
                a vendor .ko sees        freya decrypt
                                         once a key is known
```

A small C core (`native/fast.c`) carries the hot loops, entropy, xor,
substring search, so a multi GB dump still scans fast. Without a compiler
freya drops to a pure python fallback and keeps working, just slower.

## install

```sh
pip install -r requirements.txt
sh native/build.sh          builds native/fast.dll, or .so, or .dylib
python tests/test_smoke.py  checks pass, no dump required
```

Firmware dumps do not belong in this repo. Clone your own stock dump into
`dump/` at the project root (ignored by git), then point every command at
it, e.g. `python -m freya scan dump --encrypted-only`.

```sh
git clone <your-dump-repo> dump
```

## kernel bringup

Transsion devices ship a GKI kernel with no matching public source tree.
`/proc/kallsyms` on the device is usually scrambled or empty, and the dump
tool's own `bootRE/kernel_kallsyms.txt` is routinely a 0 byte placeholder.
What survives almost every time is `bootRE/boot.elf`. Image.gz carries no
ELF symbol table, but it does carry the compressed kallsyms table the
kernel itself reads at runtime. Tools like vmlinux-to-elf decode that table
and write it back out as `.symtab`. kptr_restrict only hides addresses in
`/proc/kallsyms` on a running device, the table inside the image is intact.

```sh
python -m freya bringup dump/bootRE/ikconfig dump/bootRE/boot.elf --hooks
```

This prints the toolchain, whether LTO/CFI are on, whether module
signature checking is forced (`CONFIG_MODULE_SIG_FORCE`), whether the
exported symbol table was trimmed to the GKI allowlist
(`CONFIG_TRIM_UNUSED_KSYMS`), and writes a kallsyms-format symbol file
straight off the ELF (loads into IDA, Ghidra, gdb) even on a device that
never exposed one. `--hooks` lists every `trace_android_vh_*` / `rvh_*`
compiled into that build, the attach points a closed vendor module is
meant to use instead of patching core kernel code directly. Whether a
hook may sleep depends on its call site, not on vh vs rvh: a `vh` probe
runs under the tracepoint's preempt-disabled section, and many `rvh`
hooks (scheduler ones such as `rvh_select_task_rq_fair`) run under a
raw spinlock, `p->pi_lock` in that case. Read the caller in the matching
ACK source before blocking in one.

On an itel RS4 (MT6789) dump this recovered 142843 named symbols out of
a kernel whose kallsyms file was empty, no decompile needed to get there.

## asset layer

```sh
python -m freya scan /path/to/dump --encrypted-only   map encrypted blobs
python -m freya ident PowerXtendConfig.xenc            identify one file
python -m freya hunt  system/lib64/libPowerStretch_base.so   crawl the EVP sites
python -m freya strings libPowerStretch_base.so -f lucid     grep its strings
python -m freya decrypt config.xenc -F xenc -k <hexkey> --iv <hexiv>
```

Transsion vendor libs statically link BoringSSL and decrypt through the
EVP interface. `hunt` walks `.text` for every `EVP_*Init_ex` call, names
the cipher, and classifies where the key came from.

| key source | meaning |
|------------|---------|
| `static`   | key bytes sit in the ELF, freya prints them |
| `runtime`  | key built on the stack or read from a device file, not in the dump |
| `indirect` | key arrives through a register the backtrace cannot pin |

`hunt` reads the EVP call per the BoringSSL ABI and backtraces x3/x4,
adrp+add resolves to a static pointer, add sp,# means the value got
built on the stack at runtime.

```
x0 ctx   x1 cipher   x2 engine   x3 key   x4 iv   w5 enc/dec
  |         |                      |       |
  v         v                      v       v
EVP_CipherInit_ex(ctx, EVP_aes_128_cbc(), NULL, key, iv, -1)
                                            ^       ^
                               adrp+add -> static, found in the ELF
                               add sp,# -> runtime, built on the stack
```

On this dump `libPowerStretch_base.so` decrypts `.xenc` with AES-128-CBC
and a `runtime` key pulled from a device file. That key is not recoverable
from a static dump, full stop, and freya reports exactly that instead of
faking a result. It still hands back the string leads found at the call
site so the next step (pulling the key off a live device) has a target.

## known Transsion formats

| what | envelope | cipher |
|------|----------|--------|
| `*.xenc` (lucid/PowerXtend) | none | AES-128-CBC, device key |
| `*_encry.mnn` (easypic AI models) | 0x30 byte header, then ciphertext | AES, key TBD |

## device tree

```sh
python -m freya dts dump/vendor_dtbimg/*.dtb --compat
```

Decompiles a `.dtb` with `dtc` (must be on PATH) and lists every distinct
`compatible` string with how many nodes use it. Useful for mainline
bringup, cross-check each string against `Documentation/devicetree/
bindings/` to see what already has a mainline binding and what a vendor
invented on its own. On the itel RS4 dump this pulled 440 distinct
compatible strings out of the base MT6789 platform tree, most of them
standard arm/mediatek bindings, the rest are vendor-only and would need
a binding written before any of this goes near a mainline devicetree.

## bootloader (MediaTek)

```sh
python -m freya lk dump/lk.img
python -m freya lk dump/lk.img --summary
```

Lists the images packed into an LK partition or a bl2_ext bundle (`lk`,
`bl2_ext`, `aee`, `lk_main_dtb`, `cert1`/`cert2`), each behind a 512 byte
header with magic `0x58881688`, then dumps every `LCM_setting_table` it
finds. That table is the panel init sequence LK sends before the kernel
loads, so a mainline panel driver can take it from the stock bootloader
instead of guessing.

```c
struct LCM_setting_table {
	u32 cmd;            /* 0xfffc delay, 0xfffd end */
	u8  count;          /* param count, or ms for a delay */
	u8  para_list[123];
};                      /* 128 bytes per entry */
```

Tables are found by shape, runs of valid 128 byte entries, not by end
marker: stock tables often stop on a zeroed slot because the caller
passes the element count. Each line prints as `dcs` or `gen`, following
MTK `DSI_set_cmdq_V2`, which sends any command byte above `0xaf` as a
generic write. Expect one copy per packed image (`lk`, `bl2_ext`, `aee`).

Unisoc devices do not boot through LK, so `lk` does not apply there.

## layout

```
freya/      ident, scan, hunt, decrypt, verify, bringup, dts, lk, native, cli
native/     fast.c + build.sh
tests/      self-contained smoke checks
```

## scope

Interoperability and defensive RE on firmware you own. Helping Transsion
bringup engineers get a symbol table and a build-config picture out of a kernel
with no public source is squarely in scope. A device-derived key stays
device-derived, freya never invents one to pretend otherwise.
