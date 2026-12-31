#!/usr/bin/env python3
"""Verify `.nsmp4` metadata and ARM loader claims cited in `crates/nord-core/src/cbin/sample.rs`.

Checks:
- `\\0hdr` author field offset (`+76..+108`): preceding bytes `+72..+76` zero, NUL-terminated
  printable ASCII, trailing bytes `+108..+112` zero.
- `\\0map` global fine tune (`+3..+6`, signed 24-bit BE): count and sorted values across samples.
- `\\0sty` leading 2 bytes (`00 00` / `00 01`): Fast Atk start-keep flag distribution.
- `\\0stk` decay loop (`decay != 0` at `+0x29`, `w1` at `+0x12`, `w3` at `+0x24`): `w3 > w1`,
  frame header bit 18 (`1 << 18`) on in-bounds loop starts, and exact EOF alignment on empty loops.
- OS v1.66 `bank0_CODE.bin` `ADD #0x7D0` scan inside `0xC01C0000..0xC01F5000` (and total count).

Output is counts, offsets, and integers only; no firmware bytes, disassembly, or vendor names
are printed or committed (D20/D128).

    uv run python tools/cbin_sample_verify.py --backup <factory.ns4b> --code <bank0_CODE.bin>
"""

from __future__ import annotations

import argparse
import collections
import json
import struct
import zipfile
from pathlib import Path

ARM_CODE_BASE = 0xC0000000
MAP_REGION_START = 0xC01C0000
MAP_REGION_END = 0xC01F5000

HDR_TAG = b"\x00hdr"
MAP_TAG = b"\x00map"
STY_TAG = b"\x00sty"
STK_TAG = b"\x00stk"

HDR_EXPECTED_LEN = 112
HDR_AUTHOR_OFF = 76
HDR_AUTHOR_END = 108
STK_LOOP_SEEK_BIT = 1 << 18


def iter_chunks(data: bytes) -> list[tuple[bytes, int, bytes]]:
    """Return `(tag, chunk_id, payload)` tuples from an `.nsmp4` starting at offset `0x3C`."""
    pos = 0x3C
    out: list[tuple[bytes, int, bytes]] = []
    while pos + 12 <= len(data):
        tag = data[pos : pos + 4]
        cid, length = struct.unpack_from(">II", data, pos + 4)
        if pos + 12 + length > len(data):
            break
        out.append((tag, cid, data[pos + 12 : pos + 12 + length]))
        pos += 12 + length
    return out


def _ror32(val: int, shift: int) -> int:
    shift &= 31
    if shift == 0:
        return val & 0xFFFFFFFF
    return ((val >> shift) | (val << (32 - shift))) & 0xFFFFFFFF


def scan_add_imm_7d0(code: bytes, base: int = ARM_CODE_BASE) -> dict[str, object]:
    """Scan an ARM code image for `ADD Rd, Rn, #0x7D0` instructions."""
    all_hits: list[int] = []
    for off in range(0, len(code) - 3, 4):
        w = struct.unpack_from("<I", code, off)[0]
        if ((w >> 21) & 0xF) == 4 and ((w >> 25) & 7) == 1:
            rot = ((w >> 8) & 0xF) * 2
            if _ror32(w & 0xFF, rot) == 0x7D0:
                all_hits.append(base + off)
    region_hits = [a for a in all_hits if MAP_REGION_START <= a < MAP_REGION_END]
    return {
        "total_hits": len(all_hits),
        "region_hits": region_hits,
    }


def verify_samples(samples: list[bytes]) -> dict[str, object]:
    """Verify `.nsmp4` `\\0hdr`, `\\0map`, `\\0sty`, and `\\0stk` invariants across samples."""
    hdr_count = 0
    hdr_len_expected = 0
    hdr_b72_76_zero = 0
    hdr_b76_nonzero = 0
    hdr_author_nul_terminated = 0
    hdr_author_max_len = 0
    hdr_author_non_ascii = 0
    hdr_tail_nonzero = 0

    map_count = 0
    fine_tunes: list[int] = []

    sty_count = 0
    sty_prefixes: collections.Counter[str] = collections.Counter()

    stk_total = 0
    decay_nz = 0
    decay_distinct: set[int] = set()
    decay_w3_gt_w1 = 0
    decay_in_bounds = 0
    decay_in_bounds_bit18 = 0
    decay_at_eof = 0
    decay_oob = 0
    sustain_in_bounds = 0
    sustain_in_bounds_bit18 = 0

    for data in samples:
        for tag, _cid, payload in iter_chunks(data):
            if tag == HDR_TAG:
                hdr_count += 1
                if len(payload) == HDR_EXPECTED_LEN:
                    hdr_len_expected += 1
                if len(payload) >= HDR_EXPECTED_LEN:
                    if payload[72:76] == b"\x00\x00\x00\x00":
                        hdr_b72_76_zero += 1
                    if payload[HDR_AUTHOR_OFF] != 0:
                        hdr_b76_nonzero += 1
                    auth = payload[HDR_AUTHOR_OFF:HDR_AUTHOR_END]
                    if 0 in auth:
                        hdr_author_nul_terminated += 1
                        nul_pos = auth.index(0)
                        if nul_pos > hdr_author_max_len:
                            hdr_author_max_len = nul_pos
                        if not all(0x20 <= b < 0x7F for b in auth[:nul_pos]):
                            hdr_author_non_ascii += 1
                    if any(payload[HDR_AUTHOR_END:HDR_EXPECTED_LEN]):
                        hdr_tail_nonzero += 1
            elif tag == MAP_TAG and len(payload) >= 6:
                map_count += 1
                ft = int.from_bytes(payload[3:6], "big", signed=True)
                if ft != 0:
                    fine_tunes.append(ft)
            elif tag == STY_TAG and len(payload) >= 2:
                sty_count += 1
                sty_prefixes[payload[:2].hex()] += 1
            elif tag == STK_TAG and len(payload) >= 0x48:
                stk_total += 1
                w1 = struct.unpack_from(">I", payload, 0x12)[0]
                w3 = struct.unpack_from(">I", payload, 0x24)[0]
                decay = struct.unpack_from(">H", payload, 0x29)[0]

                p = 0x44
                while p + 4 <= len(payload) and payload[p : p + 4] == b"\x00\x00\x00\x00":
                    p += 4
                loop_off = p + (w3 - w1) * 4 if w3 >= w1 else -1

                if decay != 0:
                    decay_nz += 1
                    decay_distinct.add(decay)
                    if w3 > w1:
                        decay_w3_gt_w1 += 1
                    if 0 <= loop_off and loop_off + 4 < len(payload):
                        decay_in_bounds += 1
                        word = struct.unpack_from(">I", payload, loop_off)[0]
                        if word & STK_LOOP_SEEK_BIT:
                            decay_in_bounds_bit18 += 1
                    elif loop_off + 4 == len(payload):
                        decay_at_eof += 1
                    else:
                        decay_oob += 1
                elif 0 <= loop_off and loop_off + 4 < len(payload):
                    sustain_in_bounds += 1
                    word = struct.unpack_from(">I", payload, loop_off)[0]
                    if word & STK_LOOP_SEEK_BIT:
                        sustain_in_bounds_bit18 += 1

    return {
        "nsmp4_count": len(samples),
        "hdr_count": hdr_count,
        "hdr_len_expected": hdr_len_expected,
        "hdr_b72_76_zero": hdr_b72_76_zero,
        "hdr_b76_nonzero": hdr_b76_nonzero,
        "hdr_author_nul_terminated": hdr_author_nul_terminated,
        "hdr_author_max_len": hdr_author_max_len,
        "hdr_author_non_ascii": hdr_author_non_ascii,
        "hdr_tail_nonzero": hdr_tail_nonzero,
        "map_count": map_count,
        "fine_tune_nonzero_values": sorted(fine_tunes),
        "sty_count": sty_count,
        "sty_prefixes": dict(sorted(sty_prefixes.items())),
        "stk_total": stk_total,
        "decay_nz": decay_nz,
        "decay_distinct": len(decay_distinct),
        "decay_w3_gt_w1": decay_w3_gt_w1,
        "decay_in_bounds": decay_in_bounds,
        "decay_in_bounds_bit18": decay_in_bounds_bit18,
        "decay_at_eof": decay_at_eof,
        "decay_oob": decay_oob,
        "sustain_in_bounds": sustain_in_bounds,
        "sustain_in_bounds_bit18": sustain_in_bounds_bit18,
    }


def load_backup_samples(backup: Path) -> list[bytes]:
    """Read raw bytes of all `.nsmp4` entries from an `.ns4b` archive."""
    with zipfile.ZipFile(backup, "r") as zf:
        return [zf.read(n) for n in zf.namelist() if n.lower().endswith(".nsmp4")]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--backup", type=Path, required=True, help="Factory .ns4b archive")
    parser.add_argument("--code", type=Path, required=False, help="OS v1.66 bank0_CODE.bin")
    args = parser.parse_args()

    out: dict[str, object] = {"samples": verify_samples(load_backup_samples(args.backup))}
    if args.code is not None:
        out["arm_7d0"] = scan_add_imm_7d0(args.code.read_bytes())
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
