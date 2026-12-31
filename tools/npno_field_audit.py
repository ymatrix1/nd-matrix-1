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


def audit_npnos(entries: list[tuple[str, bytes]]) -> dict[str, object]:
    """Summarize `.npno` header fields across `(name, bytes)` pairs."""
    ver_464 = 0
    labels_nonempty = 0
    label_non_ascii = 0
    label_trailing_nonzero = 0
    channels_dist: dict[int, int] = {}
    stroke_count = 0
    stroke_pairs = 0
    exact_stride_pairs = 0
    bad_page_bounds = 0
    eq_338_54c = 0
    vals_448: set[int] = set()
    zero_5cc = 0
    nonzero_4c9 = 0
    c4c9_ranges: dict[str, tuple[int, int]] = {}

    for name, data in entries:
        if struct.unpack_from(">H", data, 0x42)[0] == EXPECTED_VERSION:
            ver_464 += 1
        raw_lbl = data[0x88:0xA8]
        nul_pos = raw_lbl.find(b"\x00")
        head = raw_lbl[:nul_pos] if nul_pos >= 0 else raw_lbl
        if nul_pos >= 0 and any(raw_lbl[nul_pos:]):
            label_trailing_nonzero += 1
        try:
            lbl = head.decode("ascii").strip()
        except UnicodeDecodeError:
            label_non_ascii += 1
            lbl = ""
        if lbl:
            labels_nonempty += 1
        ch = struct.unpack_from(">H", data, 0x064A)[0]
        channels_dist[ch] = channels_dist.get(ch, 0) + 1
        nstrokes = struct.unpack_from(">H", data, 0x064C)[0]
        page_bytes = 1022 * ch
        spans: list[tuple[int, int]] = []
        for k in range(nstrokes):
            rec_off = 0x0756 + k * 0x76
            if rec_off + 0x76 > len(data):
                break
            rel_off = struct.unpack_from(">I", data, rec_off + 8)[0]
            npages = struct.unpack_from(">H", data, rec_off + 18)[0]
            if npages > 0:
                data_off = 0x2C + rel_off
                size = npages * page_bytes
                stroke_count += 1
                if data_off + size > len(data):
                    bad_page_bounds += 1
                spans.append((data_off, size))
        spans.sort()
        for (o1, sz1), (o2, _) in zip(spans, spans[1:]):
            stroke_pairs += 1
            if o1 + sz1 == o2:
                exact_stride_pairs += 1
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
        "label_non_ascii": label_non_ascii,
        "label_trailing_nonzero": label_trailing_nonzero,
        "channels_dist": dict(sorted(channels_dist.items())),
        "stroke_count": stroke_count,
        "stroke_pairs": stroke_pairs,
        "exact_stride_pairs": exact_stride_pairs,
        "bad_page_bounds": bad_page_bounds,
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
