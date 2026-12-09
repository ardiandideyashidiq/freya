# SPDX-License-Identifier: MIT
"""
ctypes bridge to the C fast core, pure python fallback included.

Nothing here raises if the shared lib is missing. freya still runs, just
slower. Build the core with native/build.sh.
"""
from __future__ import annotations

import ctypes
import math
import os
import re
import struct
from collections import Counter

_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(__file__))), "native")
_NAMES = ("fast.dll", "libfast.so", "libfast.dylib")

_lib = None
for _n in _NAMES:
    _p = os.path.join(_DIR, _n)
    if os.path.exists(_p):
        try:
            _lib = ctypes.CDLL(_p)
            break
        except OSError:
            _lib = None

HAVE_NATIVE = _lib is not None

if HAVE_NATIVE:
    _lib.fr_entropy.restype = ctypes.c_double
    _lib.fr_entropy.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    _lib.fr_printable.restype = ctypes.c_size_t
    _lib.fr_printable.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    _lib.fr_xor.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t]
    _lib.fr_find.restype = ctypes.c_size_t
    _lib.fr_find.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t]
    _lib.fr_xor1_guess.restype = ctypes.c_int
    _lib.fr_xor1_guess.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_double)]
    _u64p = ctypes.POINTER(ctypes.c_uint64)
    _lib.fr_elf_section.restype = ctypes.c_int
    _lib.fr_elf_section.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, _u64p, _u64p]
    for _f in (_lib.fr_elf_needed, _lib.fr_compat_tokens):
        _f.restype = ctypes.c_size_t
        _f.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t]
    for _f in (_lib.fr_lcm_scan, _lib.fr_strings):
        _f.restype = ctypes.c_size_t
        _f.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_size_t, _u64p, ctypes.c_size_t]

_NOSPACE = ctypes.c_size_t(-1).value
_COMPAT = re.compile(rb"[a-z0-9][a-z0-9-]*,[a-z0-9][a-z0-9.+_-]*")


def entropy(buf: bytes) -> float:
    """Shannon entropy in bits/byte (0..8)."""
    if not buf:
        return 0.0
    if HAVE_NATIVE:
        return _lib.fr_entropy(buf, len(buf))
    n = len(buf)
    h = 0.0
    for c in Counter(buf).values():
        p = c / n
        h -= p * math.log2(p)
    return h


def printable_ratio(buf: bytes) -> float:
    """Fraction of bytes that are printable ASCII (incl. tab/nl/cr)."""
    if not buf:
        return 0.0
    if HAVE_NATIVE:
        return _lib.fr_printable(buf, len(buf)) / len(buf)
    ok = sum(1 for b in buf if b in (9, 10, 13) or 0x20 <= b <= 0x7E)
    return ok / len(buf)


def xor(buf: bytes, key: bytes) -> bytes:
    """XOR buf with a repeating key, returns a new bytes object."""
    if not key:
        return buf
    if HAVE_NATIVE:
        out = ctypes.create_string_buffer(buf, len(buf))
        _lib.fr_xor(out, len(buf), key, len(key))
        return out.raw[: len(buf)]
    klen = len(key)
    return bytes(b ^ key[i % klen] for i, b in enumerate(buf))


def find(hay: bytes, needle: bytes) -> int:
    """Offset of needle in hay, or -1."""
    if HAVE_NATIVE and hay and needle:
        r = _lib.fr_find(hay, len(hay), needle, len(needle))
        return -1 if r == ctypes.c_size_t(-1).value else r
    return hay.find(needle)


def xor1_guess(buf: bytes) -> tuple[int, float]:
    """Best single-byte XOR key by printable ratio -> (key, score)."""
    if not buf:
        return 0, 0.0
    if HAVE_NATIVE:
        score = ctypes.c_double(0.0)
        k = _lib.fr_xor1_guess(buf, len(buf), ctypes.byref(score))
        return k & 0xFF, score.value
    best_k, best_r = 0, -1.0
    cnt = Counter(buf)
    n = len(buf)
    for k in range(256):
        pr = sum(c for b, c in cnt.items()
                 if (x := b ^ k) in (9, 10, 13) or 0x20 <= x <= 0x7E)
        r = pr / n
        if r > best_r:
            best_r, best_k = r, k
    return best_k, best_r


def _nul_list(fn, buf: bytes, cap: int) -> list[str]:
    """Call a C helper that writes NUL separated strings, growing @cap on demand."""
    while True:
        out = ctypes.create_string_buffer(cap)
        n = fn(buf, len(buf), out, cap)
        if n != _NOSPACE:
            return [x.decode("ascii", "replace") for x in out.raw[:n].split(b"\0") if x]
        cap *= 4


def _shdrs(buf: bytes):
    """Section headers as (name off, type, offset, size, link), python fallback."""
    if buf[:4] != b"\x7fELF" or len(buf) < 0x40 or buf[5] != 1:
        return []
    if buf[4] == 2:
        shoff, = struct.unpack_from("<Q", buf, 0x28)
        ent, num, = struct.unpack_from("<HH", buf, 0x3a)
        fmt, pick = "<IIQQQQII", (0, 1, 4, 5, 6)
    else:
        shoff, = struct.unpack_from("<I", buf, 0x20)
        ent, num = struct.unpack_from("<HH", buf, 0x2e)
        fmt, pick = "<IIIIIIII", (0, 1, 4, 5, 6)
    out = []
    for i in range(num):
        if shoff + (i + 1) * ent > len(buf):
            break
        f = struct.unpack_from(fmt, buf, shoff + i * ent)
        out.append(tuple(f[k] for k in pick))
    return out


def elf_section(buf: bytes, name: str) -> bytes | None:
    """Contents of section @name, None if missing or not ELF."""
    if HAVE_NATIVE:
        off, size = ctypes.c_uint64(), ctypes.c_uint64()
        if _lib.fr_elf_section(buf, len(buf), name.encode(), ctypes.byref(off), ctypes.byref(size)):
            return None
        return buf[off.value:off.value + size.value]
    hdrs = _shdrs(buf)
    strndx = struct.unpack_from("<H", buf, 0x3e if buf[4] == 2 else 0x32)[0] if hdrs else 0
    if strndx >= len(hdrs):
        return None
    names_off = hdrs[strndx][2]
    want = name.encode() + b"\0"
    for nm, _, off, size, _ in hdrs:
        if buf[names_off + nm:names_off + nm + len(want)] == want:
            return buf[off:off + size]
    return None


def elf_needed(buf: bytes) -> list[str]:
    """DT_NEEDED sonames of an ELF, [] for static or non-ELF files."""
    if HAVE_NATIVE:
        return _nul_list(_lib.fr_elf_needed, buf, 4096)
    hdrs = _shdrs(buf)
    is64 = len(buf) > 4 and buf[4] == 2
    for _, typ, off, size, link in hdrs:
        if typ != 6 or link >= len(hdrs):           # SHT_DYNAMIC
            continue
        stroff = hdrs[link][2]
        fmt, step = ("<qQ", 16) if is64 else ("<iI", 8)
        out = []
        for p in range(off, off + size - step + 1, step):
            tag, val = struct.unpack_from(fmt, buf, p)
            if tag == 0:
                break
            if tag == 1:                            # DT_NEEDED
                end = buf.find(b"\0", stroff + val)
                out.append(buf[stroff + val:end].decode("ascii", "replace"))
        return out
    return []


def compat_tokens(buf: bytes) -> list[str]:
    """Every vendor,name token in a devicetree binding file."""
    if HAVE_NATIVE:
        return _nul_list(_lib.fr_compat_tokens, buf, max(4096, len(buf) + 1))
    return [m.decode() for m in _COMPAT.findall(buf)]


def _pairs(fn, buf: bytes, arg: int, cap: int) -> list[tuple[int, int]]:
    """Call a C helper that fills (u64, u64) pairs and returns how many it found."""
    while True:
        out = (ctypes.c_uint64 * (2 * cap))()
        n = fn(buf, len(buf), arg, out, cap)
        if n <= cap:
            return [(out[2 * i], out[2 * i + 1]) for i in range(n)]
        cap = n


def lcm_scan(buf: bytes, min_cmds: int) -> list[tuple[int, int]] | None:
    """(offset, entries) of each LCM_setting_table, None without the C core."""
    return _pairs(_lib.fr_lcm_scan, buf, min_cmds, 64) if HAVE_NATIVE else None


def strings(buf: bytes, min_len: int) -> list[tuple[int, int]]:
    """(offset, length) of every run of at least @min_len bytes in 0x20..0x7e."""
    if HAVE_NATIVE:
        return _pairs(_lib.fr_strings, buf, min_len, max(1024, len(buf) // 64))
    rx = re.compile(rb"[\x20-\x7e]{%d,}" % max(min_len, 1))
    return [(m.start(), m.end() - m.start()) for m in rx.finditer(buf)]
