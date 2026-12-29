#!/usr/bin/env python3
"""Audit `.npno` header fields, version word, and OS v1.66 ARM loader constants.

Verifies the factory census counts and ARM constants cited in
`docs/specs/cbin-and-presets.md` section 5.2. Output is numbers and counts only;
no firmware bytes, disassembly, or vendor data are printed or committed.

    uv run python tools/npno_field_audit.py --backup <factory.ns4b> --code <bank0_CODE.bin>
"""

from __future__ import annotations

import argparse
import struct
import zipfile
from pathlib import Path

ARM_CODE_BASE = 0xC0000000
VERSION_LITERAL_ADDR = 0xC00B90D8
EXPECTED_VERSION = 0x464
TABLE_LEN = 128


def check_arm_version_literal(code: bytes, base: int = ARM_CODE_BASE) -> dict[str, int]:
    """Read the `.npno` format version literal checked before the 10-table copy loop."""
    off = VERSION_LITERAL_ADDR - base
    val = struct.unpack_from("<I", code, off)[0]
    return {"addr": VERSION_LITERAL_ADDR, "value": val}


def _ascii_nul(buf: bytes) -> str:
    return buf.split(b"\x00", 1)[0].decode("ascii", "replace").strip()


def audit_npnos(entries: list[tuple[str, bytes]]) -> dict[str, object]:
    """Summarize `.npno` header fields across `(name, bytes)` pairs."""
    ver_464 = 0
    labels_nonempty = 0
    eq_338_54c = 0
    vals_448: set[int] = set()
    zero_5cc = 0
    nonzero_4c9 = 0
    c4c9_ranges: dict[str, tuple[int, int]] = {}

    for name, data in entries:
        if struct.unpack_from(">H", data, 0x42)[0] == EXPECTED_VERSION:
            ver_464 += 1
        if _ascii_nul(data[0x88:0xA8]):
            labels_nonempty += 1
        if data[0x338 : 0x338 + TABLE_LEN] == data[0x54C : 0x54C + TABLE_LEN]:
            eq_338_54c += 1
        vals_448.update(data[0x448 : 0x448 + TABLE_LEN])
        if data[0x5CC] == 0:
            zero_5cc += 1
        t4c9 = data[0x4C9 : 0x4C9 + TABLE_LEN]
        if any(t4c9):
            nonzero_4c9 += 1
        c4c9_ranges[name] = (min(t4c9), max(t4c9))

    return {
        "npno_count": len(entries),
        "ver_0x464_count": ver_464,
        "labels_nonempty": labels_nonempty,
        "eq_338_54c": eq_338_54c,
        "vals_448": sorted(vals_448),
        "zero_5cc": zero_5cc,
        "nonzero_4c9": nonzero_4c9,
        "c4c9_ranges": c4c9_ranges,
    }


def load_backup_npnos(backup: Path) -> list[tuple[str, bytes]]:
    """Read all `.npno` entries from an `.ns4b` archive."""
    with zipfile.ZipFile(backup, "r") as zf:
        return [(n, zf.read(n)) for n in sorted(zf.namelist()) if n.lower().endswith(".npno")]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--backup", type=Path, help="Factory .ns4b backup archive")
    ap.add_argument("--code", type=Path, help="Unpacked bank0_CODE.bin image")
    ns = ap.parse_args(argv)
    if ns.code:
        res = check_arm_version_literal(ns.code.read_bytes())
        print(f"version literal {res['addr']:#x} = {res['value']:#x}")
    if ns.backup:
        res = audit_npnos(load_backup_npnos(ns.backup))
        summary = {k: v for k, v in res.items() if k != "c4c9_ranges"}
        print(summary)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
