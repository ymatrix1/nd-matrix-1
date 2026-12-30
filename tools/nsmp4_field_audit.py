#!/usr/bin/env python3
"""Audit `meta` (`atem`), `\\0sty` 4.2 extension, and `\\0stk` `+0x3E` in `.nsmp4` and ARM code.

Verifies the census counts and `atem` hit locations cited in
`docs/specs/cbin-and-presets.md` section 5.3. Output is numbers and counts only;
no firmware bytes, disassembly, or vendor data are printed or committed.

    uv run python tools/nsmp4_field_audit.py --backup <factory.ns4b> --code <bank0_CODE.bin>
"""

from __future__ import annotations

import argparse
import collections
import struct
import zipfile
from pathlib import Path

ARM_CODE_BASE = 0xC0000000
ATEM_UPPER_LIMIT = 0xC00A0000
ATEM_TAG = b"atem"
ATEM_WITH_VERSION = b"atem\x01\x00\x00\x00"
STY_TAG = b"\x00sty"
STK_TAG = b"\x00stk"
STY_42_LEN = 108
STK_3E_OFFSET = 0x3E


def scan_atem(code: bytes, base: int = ARM_CODE_BASE) -> dict[str, object]:
    """Scan an ARM code image for `atem` occurrences."""
    hits: list[int] = []
    pos = 0
    while True:
        idx = code.find(ATEM_TAG, pos)
        if idx < 0:
            break
        hits.append(base + idx)
        pos = idx + 1
    aligned = sum(1 for h in hits if h % 4 == 0)
    above = [h for h in hits if h >= ATEM_UPPER_LIMIT]
    with_ver = [
        base + (h - base) for h in hits if code[h - base : h - base + 8] == ATEM_WITH_VERSION
    ]
    return {
        "total": len(hits),
        "aligned": aligned,
        "at_or_above_c00a0000": above,
        "atem_v1_addrs": with_ver,
    }


def iter_chunks(data: bytes) -> list[tuple[bytes, bytes]]:
    """Return `(tag, payload)` pairs from an `.nsmp4` starting at offset `0x3C`."""
    pos = 0x3C
    out: list[tuple[bytes, bytes]] = []
    while pos + 12 <= len(data):
        tag = data[pos : pos + 4]
        _cid, length = struct.unpack_from(">II", data, pos + 4)
        if pos + 12 + length > len(data):
            break
        out.append((tag, data[pos + 12 : pos + 12 + length]))
        pos += 12 + length
    return out


def audit_samples(samples: list[tuple[str, bytes]]) -> dict[str, object]:
    """Summarize 108-byte `\\0sty` tails and `\\0stk` `+0x3E` floats across samples."""
    sty_tails: collections.Counter[bytes] = collections.Counter()
    stk_total = 0
    stk_eq_20 = 0
    stk_eq_0 = 0
    stk_other_vals: list[float] = []
    stk_other_files: set[str] = set()

    for name, data in samples:
        for tag, payload in iter_chunks(data):
            if tag == STY_TAG and len(payload) == STY_42_LEN:
                sty_tails[bytes(payload[92:108])] += 1
            elif tag == STK_TAG and len(payload) >= STK_3E_OFFSET + 4:
                stk_total += 1
                val = struct.unpack_from(">f", payload, STK_3E_OFFSET)[0]
                if val == 20.0:
                    stk_eq_20 += 1
                elif val == 0.0:
                    stk_eq_0 += 1
                else:
                    stk_other_vals.append(val)
                    stk_other_files.add(name)

    reserved_zero = all(
        tail[0] == 0 and tail[1] == 0 and tail[13] == 0 and tail[14] == 0 and tail[15] == 0
        for tail in sty_tails
    )
    cats = dict(
        sorted(
            collections.Counter(n.split("/")[1] if "/" in n else n for n in stk_other_files).items()
        )
    )
    return {
        "nsmp4_count": len(samples),
        "sty_108_count": sum(sty_tails.values()),
        "sty_108_tail_counts": sorted(sty_tails.values(), reverse=True),
        "sty_108_reserved_zero": reserved_zero,
        "stk_total": stk_total,
        "stk_eq_20": stk_eq_20,
        "stk_eq_0": stk_eq_0,
        "stk_other_strokes": len(stk_other_vals),
        "stk_other_files": len(stk_other_files),
        "stk_other_min": min(stk_other_vals) if stk_other_vals else None,
        "stk_other_max": max(stk_other_vals) if stk_other_vals else None,
        "stk_other_categories": cats,
    }


def load_backup_samples(backup: Path) -> list[tuple[str, bytes]]:
    """Read all `.nsmp4` entries from an `.ns4b` archive."""
    with zipfile.ZipFile(backup, "r") as zf:
        return [(n, zf.read(n)) for n in zf.namelist() if n.lower().endswith(".nsmp4")]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--backup", type=Path, help="Factory .ns4b backup archive")
    ap.add_argument("--code", type=Path, help="Unpacked bank0_CODE.bin image")
    ns = ap.parse_args(argv)
    if ns.code:
        res = scan_atem(ns.code.read_bytes())
        print(
            f"atem: total={res['total']} aligned={res['aligned']} "
            f"at_or_above_c00a0000={len(res['at_or_above_c00a0000'])} "
            f"v1_addrs={[hex(a) for a in res['atem_v1_addrs']]}"
        )
    if ns.backup:
        res = audit_samples(load_backup_samples(ns.backup))
        print(res)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
