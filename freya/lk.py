# SPDX-License-Identifier: MIT
"""MediaTek LK images: packed partitions and LCM_setting_table panel init tables."""
from __future__ import annotations

import struct
from dataclasses import dataclass

from . import native

MTK_MAGIC = 0x58881688
HDR_SIZE = 0x200

ENTRY = 128             # u32 cmd, u8 count, u8 para_list[123]
DELAY, END = 0xfffc, 0xfffd
FLAGS = range(0xfffa, 0xffff)
MAX_PARAMS = ENTRY - 5


@dataclass
class Part:
    offset: int
    name: str
    size: int
    load: int

    def __str__(self) -> str:
        load = "any" if self.load == 0xffffffff else f"{self.load:#x}"
        return f"{self.offset:#010x}  {self.name:<14} {self.size:>9}  load={load}"


@dataclass
class Cmd:
    cmd: int
    data: bytes

    @property
    def generic(self) -> bool:
        # MTK DSI_set_cmdq_V2 sends cmd > 0xaf as a generic write
        return self.cmd > 0xaf

    def __str__(self) -> str:
        if self.cmd == DELAY:
            return f"delay {self.data[0]} ms"
        if self.cmd in FLAGS:
            return f"flag {self.cmd:#x} {self.data.hex(' ')}"
        kind = "gen" if self.generic else "dcs"
        return f"{kind} {self.cmd:02x} {self.data.hex(' ')}".rstrip()


@dataclass
class Table:
    offset: int
    cmds: list[Cmd]


def parts(data: bytes) -> list[Part]:
    out = []
    magic = struct.pack("<I", MTK_MAGIC)
    off = data.find(magic)
    while off >= 0:
        if off + 0x30 <= len(data):
            size, = struct.unpack_from("<I", data, off + 4)
            name = data[off + 8:off + 40].split(b"\0")[0].decode("ascii", "replace")
            load, = struct.unpack_from("<I", data, off + 40)
            if name and name.isprintable():
                out.append(Part(off, name, size, load))
        off = data.find(magic, off + 4)
    return out


def owner(parts_: list[Part], offset: int) -> str:
    for p in parts_:
        if p.offset + HDR_SIZE <= offset < p.offset + HDR_SIZE + p.size:
            return p.name
    return "?"


def _entry(data: bytes, off: int) -> Cmd | None:
    if off < 0 or off + ENTRY > len(data):
        return None
    cmd, n = struct.unpack_from("<IB", data, off)
    if cmd in FLAGS:
        used, val = 5, bytes([n])
    elif cmd <= 0xff and n <= MAX_PARAMS and (cmd or n):  # all zero = padding
        used, val = 5 + n, data[off + 5:off + 5 + n]
    else:
        return None
    if any(data[off + used:off + ENTRY]):
        return None
    return Cmd(cmd, val)


def lcm_tables(data: bytes, min_cmds: int = 8) -> list[Table]:
    runs = native.lcm_scan(data, min_cmds)
    if runs is not None:
        return [Table(off, [_entry(data, off + i * ENTRY) for i in range(cnt)]) for off, cnt in runs]
    out = []
    off, last = 0, len(data) - ENTRY
    while off <= last:
        # cheap reject: cmd bits 16..31 and the entry tail are zero
        if data[off + 2] or data[off + 3] or any(data[off + 124:off + 128]):
            off += 4
            continue
        cmds, p = [], off
        while (c := _entry(data, p)) is not None and c.cmd != END:
            cmds.append(c)
            p += ENTRY
        if len(cmds) >= min_cmds and any(c.cmd <= 0xff for c in cmds):
            out.append(Table(off, cmds))
            off = p
        else:
            off += 4
    return out
