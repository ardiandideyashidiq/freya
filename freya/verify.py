# SPDX-License-Identifier: MIT
"""
Plaintext sniffing. Did a decrypt attempt produce something real.

Used both to label scan results and to auto-confirm a decrypt guess.
Returns a short format name or None. Kept cheap, headers plus a light
structural check, never a full parse.
"""
from __future__ import annotations

from . import native

_MAGICS = {
    b"<?xml": "xml",
    b"\x89PNG\r\n\x1a\n": "png",
    b"\xff\xd8\xff": "jpeg",
    b"PK\x03\x04": "zip",
    b"\x1f\x8b": "gzip",
    b"\x28\xb5\x2f\xfd": "zstd",
    b"\x7fELF": "elf",
    b"dex\n": "dex",
}


def sniff(buf: bytes) -> str | None:
    """Best-effort format name for a plaintext buffer, else None."""
    if not buf:
        return None
    for magic, name in _MAGICS.items():
        if buf.startswith(magic):
            return name

    head = buf[:256].lstrip()
    if head[:1] in (b"<", b"{", b"[") and native.printable_ratio(buf[:4096]) > 0.9:
        return "xml" if head[:1] == b"<" else "json"

    if _looks_mnn(buf):
        return "mnn-model"

    # mostly text, low entropy, catches config/csv/ini/plist
    if native.printable_ratio(buf[:4096]) > 0.95 and native.entropy(buf[:4096]) < 6.0:
        return "text"
    return None


def _looks_mnn(buf: bytes) -> bool:
    if len(buf) < 64:
        return False
    root = int.from_bytes(buf[:4], "little")
    if not 0 < root < len(buf):
        return False
    return native.printable_ratio(buf[0x40:0x60]) > 0.8


def looks_decrypted(buf: bytes) -> bool:
    """True once a buffer stops looking encrypted, low-ish entropy or a
    recognised format. Used to score brute force decrypt attempts."""
    if sniff(buf):
        return True
    return native.entropy(buf[:65536]) < 7.3
