# SPDX-License-Identifier: MIT
"""
File identification. Magic signatures plus Transsion-specific formats.

Returns a small record describing what a blob is, and whether it looks
encrypted. Deliberately lightweight. Header bytes plus entropy, no parse
of the whole thing.
"""
from __future__ import annotations

from dataclasses import dataclass, field

from . import native

# (offset, signature bytes, label). first match wins.
_MAGIC: list[tuple[int, bytes, str]] = [
    (0, b"\x7fELF", "elf"),
    (0, b"PK\x03\x04", "zip/apk/jar"),
    (0, b"dex\n", "dex"),
    (0, b"\x89PNG\r\n\x1a\n", "png"),
    (0, b"\xff\xd8\xff", "jpeg"),
    (0, b"RIFF", "riff"),
    (0, b"\x1f\x8b", "gzip"),
    (0, b"BZh", "bzip2"),
    (0, b"\xfd7zXZ\x00", "xz"),
    (0, b"\x28\xb5\x2f\xfd", "zstd"),
    (0, b"\x04\x22\x4d\x18", "lz4"),
    (0, b"ANDROID!", "android-boot"),
    (0, b"<?xml", "xml"),
    (0, b"<", "xml?"),
    (0, b"{", "json?"),
    (0, b"AVB0", "avb-vbmeta"),
    (0, b"AVBf", "avb-footer"),
    (0, b"\xd0\x0d\xfe\xed", "dtb"),
    (0, b"MNN", "mnn-model"),
    (0, b"OBTl", "tflite?"),
    (0, b"\x00asm", "wasm"),
]

# MNN flatbuffers often start with a u32 offset to the root table instead
# of an ASCII magic. treated as a soft hint in classify().

ENCRYPTED = "encrypted?"


@dataclass
class Ident:
    label: str
    entropy: float
    size: int
    printable: float
    note: str = ""
    extra: dict = field(default_factory=dict)

    @property
    def likely_encrypted(self) -> bool:
        if self.label == ENCRYPTED or self.label.startswith("transsion-"):
            return True
        return self.entropy >= 7.8 and self.printable < 0.35 and self.label == "unknown"


def _is_flatbuffer_mnn(buf: bytes) -> bool:
    # plain MNN carries a little-endian u32 root offset within the file,
    # then a UUID-ish ascii run early on, seen in vendor Transsion_Segment_Pre.mnn
    if len(buf) < 64:
        return False
    root = int.from_bytes(buf[:4], "little")
    if not (0 < root < len(buf)):
        return False
    window = buf[0x40:0x60]
    return native.printable_ratio(window) > 0.8


def classify(buf: bytes, name: str = "") -> Ident:
    """Identify a blob. name (path or filename) picks out vendor formats."""
    size = len(buf)
    ent = native.entropy(buf[:65536]) if size else 0.0
    pr = native.printable_ratio(buf[:4096]) if size else 0.0

    # vendor-specific overrides, keyed on extension
    low = name.lower()
    if low.endswith(".xenc"):
        return Ident("transsion-xenc", ent, size, pr,
                     note="lucid/PowerXtend encrypted XML (AES, see hunt)")
    if low.endswith("_encry.mnn") or low.endswith(".emnn"):
        return Ident("transsion-encry-mnn", ent, size, pr,
                     note="encrypted MNN; 0x30-byte header then ciphertext")

    for off, sig, label in _MAGIC:
        if buf[off:off + len(sig)] == sig:
            if label == "mnn-model" or (label.endswith("?") and ent >= 7.8):
                continue
            return Ident(label, ent, size, pr)

    if _is_flatbuffer_mnn(buf):
        return Ident("mnn-model", ent, size, pr, note="flatbuffer, no ascii magic")

    label = ENCRYPTED if (ent >= 7.8 and pr < 0.35) else "unknown"
    return Ident(label, ent, size, pr)
