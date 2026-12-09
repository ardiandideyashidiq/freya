# SPDX-License-Identifier: MIT
"""
Device tree extraction. dtb -> dts, plus a compatible-string inventory
for cross-checking against mainline bindings.
"""
from __future__ import annotations

import os
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass

from . import native

_COMPAT = re.compile(r'compatible\s*=\s*((?:"[^"]*"\s*,?\s*)+);')


@dataclass
class Compat:
    string: str
    count: int


def decompile(dtb_path: str, dts_path: str | None = None) -> str:
    """dtb -> dts via dtc. Raises FileNotFoundError if dtc is not on PATH."""
    dts_path = dts_path or dtb_path.rsplit(".", 1)[0] + ".dts"
    subprocess.run(["dtc", "-I", "dtb", "-O", "dts", dtb_path, "-o", dts_path],
                    capture_output=True, check=True)
    return dts_path


def mainline_compatibles(linux_tree: str) -> set[str]:
    """Every vendor,name token under Documentation/devicetree/bindings of a Linux tree."""
    root = os.path.join(linux_tree, "Documentation", "devicetree", "bindings")
    if not os.path.isdir(root):
        raise FileNotFoundError(f"{root}: not a Linux source tree")
    paths = [os.path.join(d, f) for d, _, files in os.walk(root)
             for f in files if f.endswith((".yaml", ".txt"))]
    with ThreadPoolExecutor() as pool:     # ~6500 small files, reads release the GIL
        blobs = pool.map(_read, paths)
        return {t for b in blobs for t in native.compat_tokens(b)}


def _read(path: str) -> bytes:
    with open(path, "rb") as fh:
        return fh.read()


def compatibles(dts_path: str) -> list[Compat]:
    """Every distinct compatible string in a dts, with how many nodes use it."""
    text = open(dts_path, encoding="utf-8", errors="replace").read()
    seen: dict[str, int] = {}
    for m in _COMPAT.finditer(text):
        for s in re.findall(r'"([^"]*)"', m.group(1)):
            seen[s] = seen.get(s, 0) + 1
    return sorted((Compat(k, v) for k, v in seen.items()), key=lambda c: c.string)
