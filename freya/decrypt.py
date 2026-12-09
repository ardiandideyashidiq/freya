# SPDX-License-Identifier: MIT
"""
Decryption backends (pycryptodome) and Transsion format wrappers.
Nothing here invents a key, see hunt.py for that.
"""
from __future__ import annotations

from dataclasses import dataclass

from Crypto.Cipher import AES, ARC4

from . import native, verify


@dataclass
class Result:
    data: bytes
    scheme: str
    confirmed: str | None   # format name if plaintext was recognised

    @property
    def ok(self) -> bool:
        return self.confirmed is not None


def _unpad(data: bytes) -> bytes:
    """Strip PKCS#7 if the trailing byte makes sense, else return as-is."""
    if not data:
        return data
    n = data[-1]
    if 1 <= n <= 16 and data.endswith(bytes([n]) * n):
        return data[:-n]
    return data


def aes(data: bytes, key: bytes, mode: str = "cbc", iv: bytes = b"\x00" * 16) -> bytes:
    mode = mode.lower()
    if mode == "cbc":
        return _unpad(AES.new(key, AES.MODE_CBC, iv).decrypt(data))
    if mode == "ecb":
        return _unpad(AES.new(key, AES.MODE_ECB).decrypt(data))
    if mode == "ctr":
        from Crypto.Util import Counter
        ctr = Counter.new(128, initial_value=int.from_bytes(iv, "big"))
        return AES.new(key, AES.MODE_CTR, counter=ctr).decrypt(data)
    if mode == "cfb":
        return AES.new(key, AES.MODE_CFB, iv).decrypt(data)
    raise ValueError(f"unknown AES mode: {mode}")


def rc4(data: bytes, key: bytes) -> bytes:
    return ARC4.new(key).decrypt(data)


def xor(data: bytes, key: bytes) -> bytes:
    return native.xor(data, key)


# Transsion format wrappers.

# _encry.mnn header is 0x30 bytes of size fields, ciphertext follows.
ENCRY_MNN_HEADER = 0x30


def encry_mnn(blob: bytes, key: bytes, mode: str = "cbc",
              iv: bytes = b"\x00" * 16) -> Result:
    """Decrypt a Transsion _encry.mnn. Skip the header, AES the rest."""
    body = blob[ENCRY_MNN_HEADER:]
    plain = aes(body, key, mode, iv)
    return Result(plain, f"encry_mnn/aes-{len(key)*8}-{mode}", verify.sniff(plain))


def xenc(blob: bytes, key: bytes, iv: bytes = b"\x00" * 16) -> Result:
    """Decrypt a lucid/PowerXtend .xenc. AES-128-CBC, no envelope.
    The device-side key does not live in the dump, supply one recovered
    some other way (pulled off a live device, not mined from this blob)."""
    plain = aes(blob, key, "cbc", iv)
    return Result(plain, "xenc/aes-128-cbc", verify.sniff(plain))


# key-less fallbacks.

def brute_xor(blob: bytes) -> Result | None:
    """Single-byte XOR recovery, pick the key with best printable ratio
    then confirm the result actually sniffs as a known format."""
    key, score = native.xor1_guess(blob[:65536])
    if score < 0.9:
        return None
    plain = native.xor(blob, bytes([key]))
    return Result(plain, f"xor/0x{key:02x}", verify.sniff(plain))


def try_all(blob: bytes, key: bytes | None = None) -> list[Result]:
    """Run the cheap key-less schemes plus whatever a supplied key enables.
    Returns only the hits that produced recognisable plaintext."""
    out: list[Result] = []
    x = brute_xor(blob)
    if x and x.ok:
        out.append(x)
    if key:
        for mode in ("cbc", "ecb", "ctr"):
            try:
                plain = aes(blob, key, mode)
            except ValueError:
                continue
            fmt = verify.sniff(plain)
            if fmt:
                out.append(Result(plain, f"aes-{len(key)*8}-{mode}", fmt))
    return out
