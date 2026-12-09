# SPDX-License-Identifier: MIT
"""Vendor blob closure: every vendor/odm file an ELF pulls in through DT_NEEDED."""
from __future__ import annotations

import os
from dataclasses import dataclass, field

from . import native

VENDOR_LIBS = ("vendor/lib64", "vendor/lib64/hw", "vendor/lib64/egl", "odm/lib64",
               "vendor/lib", "vendor/lib/hw", "vendor/lib/egl", "odm/lib")
SYSTEM_LIBS = ("system/lib64", "system/lib", "system/system/lib64", "system/system/lib",
               "system_ext/lib64", "system_ext/lib")


@dataclass
class Closure:
    blobs: list[str] = field(default_factory=list)          # dump-relative, vendor/odm
    system: set[str] = field(default_factory=set)            # provided by system (LL-NDK, VNDK)
    missing: dict[str, str] = field(default_factory=dict)    # soname -> first user


def needed(path: str) -> tuple[bool, list[str]]:
    """(is 64 bit, DT_NEEDED sonames), (False, []) for anything not ELF."""
    try:
        with open(path, "rb") as fh:
            buf = fh.read()
    except OSError:
        return False, []
    return buf[4:5] == b"\x02", native.elf_needed(buf)


class Index:
    """soname -> dump-relative path, split by bitness, vendor before system."""

    def __init__(self, dump: str):
        self.dump = dump
        self.vendor = {32: {}, 64: {}}
        self.system = {32: set(), 64: set()}
        for d in VENDOR_LIBS:
            for name in _ls(dump, d):
                self.vendor[64 if "lib64" in d else 32].setdefault(name, f"{d}/{name}")
        for d in SYSTEM_LIBS:
            self.system[64 if "lib64" in d else 32].update(_ls(dump, d))


def _ls(dump: str, d: str) -> list[str]:
    full = os.path.join(dump, d)
    return [f for f in os.listdir(full) if f.endswith(".so")] if os.path.isdir(full) else []


def closure(dump: str, roots: list[str], index: Index | None = None) -> Closure:
    idx = index or Index(dump)
    out = Closure()
    todo = list(dict.fromkeys(roots))
    seen = set(todo)
    while todo:
        rel = todo.pop(0)
        out.blobs.append(rel)
        is64, libs = needed(os.path.join(dump, rel))
        bits = 64 if is64 else 32
        for lib in libs:
            if lib in idx.vendor[bits]:
                dep = idx.vendor[bits][lib]
                if dep not in seen:
                    seen.add(dep)
                    todo.append(dep)
            elif lib in idx.system[bits]:
                out.system.add(lib)
            else:
                out.missing.setdefault(lib, rel)
    return out


def sections(dump: str, groups: list[tuple[str, list[str], list[str]]]):
    """groups of (title, ELF roots, extra files) -> ([(title, files)], shared, Closure).
    a lib pulled in by more than one group moves to shared, every file is listed once."""
    idx = Index(dump)
    total = Closure()
    per = []
    for title, roots, extra in groups:
        c = closure(dump, roots, idx)
        total.system |= c.system
        for lib, user in c.missing.items():
            total.missing.setdefault(lib, user)
        per.append((title, set(roots), c.blobs + extra))
    users = {}
    for _, _, files in per:
        for f in set(files):
            users[f] = users.get(f, 0) + 1
    roots = set().union(*(r for _, r, _ in per)) if per else set()
    shared = sorted(f for f, n in users.items() if n > 1 and f not in roots)
    seen = set(shared)
    out = []
    for title, _, files in per:
        mine = [f for f in dict.fromkeys(files) if f not in seen]
        seen.update(mine)
        if mine:
            out.append((title, mine))
    total.blobs = [f for _, fs in out for f in fs] + shared
    return out, shared, total
