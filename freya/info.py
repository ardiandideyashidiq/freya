# SPDX-License-Identifier: MIT
"""Device identity across partitions: one build.prop key per row, one partition per column."""
from __future__ import annotations

import os

PROP_FILES = ("build.prop", "default.prop", "prop.default")
KEYS = (
    "ro.product.vendor.brand", "ro.product.vendor.model", "ro.product.vendor.device",
    "ro.product.board", "ro.board.platform", "ro.soc.manufacturer", "ro.soc.model",
    "ro.build.version.release", "ro.build.version.sdk", "ro.build.version.security_patch",
    "ro.vendor.build.security_patch", "ro.product.first_api_level", "ro.board.api_level",
    "ro.board.first_api_level", "ro.vndk.version", "ro.build.display.id",
    "ro.vendor.build.fingerprint", "ro.treble.enabled", "ro.build.ab_update",
    "ro.virtual_ab.enabled", "ro.boot.dynamic_partitions",
)


def props(path: str) -> dict[str, str]:
    out = {}
    with open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            key, sep, val = line.strip().partition("=")
            if sep and not key.startswith("#"):
                out[key] = val
    return out


def partitions(dump: str) -> dict[str, dict[str, str]]:
    """partition dir -> merged props of every prop file under it."""
    out: dict[str, dict[str, str]] = {}
    for dirpath, _, files in os.walk(dump):
        for f in files:
            if f in PROP_FILES:
                rel = os.path.relpath(dirpath, dump).replace(os.sep, "/")
                out.setdefault(rel.split("/")[0], {}).update(props(os.path.join(dirpath, f)))
    return out


def table(parts: dict[str, dict[str, str]], keys=KEYS) -> list[tuple[str, dict[str, str]]]:
    """Rows of (key, {partition: value}) for keys set in at least one partition."""
    rows = []
    for k in keys:
        vals = {p: v[k] for p, v in parts.items() if k in v}
        if vals:
            rows.append((k, vals))
    return rows
