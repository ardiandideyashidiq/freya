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
from collections import Counter

_DIR = os.path.join(os.path.dirname(os.path.dirname(__file__)), "native")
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
