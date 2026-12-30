#!/usr/bin/env python3
"""Verify constants in `fx/mod1_rate.rs` and `fx/fw_delay_ens.rs` against repo data and local
firmware images (zero firmware bytes or disassembly embedded, D20/D128).

Checks:
- `RM_RATE_128` endpoints match `RING_MOD_CARRIER_RANGE_HZ` in `mod1_rate.rs`.
- `docs/research/data/fx-mod1-dense.csv` matches `RM_RATE_128` (type 4, `0xb0494`, `v >= 2`) and
  the linear LFO rate law `0x3200 + v * 0x4000` (type 0, `0xc1562`, `v >= 2`).
- Optional `--code bank0_CODE.bin`: verifies `RM_RATE_128[i] == u32_le[0x441134 + 4*i] << 8`
  for all 128 entries (v1.66).
- `fw_delay_ens.rs` constants (`MOD2_TYPE`, `RATE`, `AMOUNT_AT_ZERO`, `AMOUNT_AT_FULL`) match
  `tools/fx_delay_ens.py` across all 128 feedback values for both types.
- Optional `--core1` / `--core2`: verifies the delay ensemble routine (`0x1243EF`, core 1) matches
  Mod 2 ENS (`0x123A7B`, core 2) on all 371 parcels except `0x1243FC` and shares the identical
  1025-word table.

Usage:
    uv run python tools/verify_fx_mod1rate_delay_ens.py
    uv run python tools/verify_fx_mod1rate_delay_ens.py \
        --code target/fw_unpacked/bank0_CODE.bin \
        --core1 .reference/lle166/FX/core1_sram.bin \
        --core2 .reference/lle166/FX/core2_sram.bin
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import fx_delay_ens

ROOT = Path(__file__).resolve().parents[1]
MOD1_RATE_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "mod1_rate.rs"
FW_MOD1_REST_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_mod1_rest.rs"
FW_DELAY_ENS_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_ens.rs"
MOD1_DENSE_CSV = ROOT / "docs" / "research" / "data" / "fx-mod1-dense.csv"

FIRMWARE_FRAME_RATE_HZ = 43_402.34375
#: Offset in OS v1.66 `bank0_CODE.bin` of the 128-entry Ring Mod rate table (`word >> 8`).
RM_TABLE_CODE_OFFSET_V166 = 0x441134
#: Linear LFO increment law for Mod 1 types 0..3 (`kFx1RateClkDiv` raw `v`).
LFO_RATE_BASE = 0x3200
LFO_RATE_STEP = 0x4000


def parse_rm_rate_128(path: Path = FW_MOD1_REST_RS) -> list[int]:
    """Read the 128 words of `RM_RATE_128` from `fw_mod1_rest.rs`."""
    src = path.read_text(encoding="utf-8")
    m = re.search(r"const RM_RATE_128:\s*\[u32;\s*128\]\s*=\s*\[(.*?)\];", src, re.S)
    if not m:
        raise ValueError(f"RM_RATE_128 not found in {path}")
    words = [int(x, 16) for x in re.findall(r"0x[0-9a-fA-F]+", m.group(1))]
    if len(words) != 128:
        raise ValueError(f"expected 128 RM_RATE_128 entries, got {len(words)}")
    return words


def parse_mod1_rate_endpoints(path: Path = MOD1_RATE_RS) -> tuple[int, int]:
    """Read the two hex words inside `RING_MOD_CARRIER_RANGE_HZ` in `mod1_rate.rs`."""
    src = path.read_text(encoding="utf-8")
    m = re.search(r"pub const RING_MOD_CARRIER_RANGE_HZ:.*?=\s*\((.*?)\);", src, re.S)
    if not m:
        raise ValueError(f"RING_MOD_CARRIER_RANGE_HZ not found in {path}")
    hexes = [int(x.replace("_", ""), 16) for x in re.findall(r"0x[0-9a-fA-F_]+", m.group(1))]
    if len(hexes) != 2:
        raise ValueError(f"expected 2 endpoint words, got {len(hexes)}")
    return hexes[0], hexes[1]


def parse_delay_ens_constants(path: Path = FW_DELAY_ENS_RS) -> dict[str, object]:
    """Read `MOD2_TYPE`, `RATE`, `AMOUNT_AT_ZERO`, and `AMOUNT_AT_FULL` from `fw_delay_ens.rs`."""
    src = path.read_text(encoding="utf-8")
    m_type = re.search(r"const MOD2_TYPE:\s*u8\s*=\s*(\d+);", src)
    m_rate = re.search(r"const RATE:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(\d+)\];", src)
    m_hi = re.search(r"const AMOUNT_AT_ZERO:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(\d+)\];", src)
    m_lo = re.search(r"const AMOUNT_AT_FULL:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(\d+)\];", src)
    if not all((m_type, m_rate, m_hi, m_lo)):
        raise ValueError(f"missing constants in {path}")
    assert m_type and m_rate and m_hi and m_lo
    return {
        "mod2_type": int(m_type.group(1)),
        "rate": (int(m_rate.group(1)), int(m_rate.group(2))),
        "amount_at_zero": (int(m_hi.group(1)), int(m_hi.group(2))),
        "amount_at_full": (int(m_lo.group(1)), int(m_lo.group(2))),
    }


def rust_delay_ens_amount(hi: int, lo: int, fb: int) -> int:
    """Mirror `fw_delay_ens::amount` using integer ceil division."""
    return hi - ((hi - lo) * fb + 126) // 127


def check_mod1_rate_dense(rm_tab: list[int], csv_path: Path = MOD1_DENSE_CSV) -> dict[str, int]:
    """Compare `fx-mod1-dense.csv` type 4 and type 0 rate knots (`v >= 2`)."""
    t4_checked = t4_bad = 0
    t0_checked = t0_bad = 0
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            v = int(row["value"])
            if v < 2:
                continue
            w = int(row["word"], 16)
            if row["type"] == "4" and row["dm_word"] == "0xb0494":
                t4_checked += 1
                if w != rm_tab[v]:
                    t4_bad += 1
            elif row["type"] == "0" and row["dm_word"] == "0xc1562":
                t0_checked += 1
                if w != LFO_RATE_BASE + v * LFO_RATE_STEP:
                    t0_bad += 1
    return {
        "rm_dense_checked": t4_checked,
        "rm_dense_bad": t4_bad,
        "lfo_dense_checked": t0_checked,
        "lfo_dense_bad": t0_bad,
    }


def check_rm_table_in_code(
    rm_tab: list[int], code: bytes, offset: int = RM_TABLE_CODE_OFFSET_V166
) -> int:
    """Return number of differing entries between `RM_RATE_128` and `u32_le << 8` at `offset`."""
    words = struct.unpack_from("<128I", code, offset)
    return sum(1 for a, b in zip(rm_tab, words, strict=True) if a != (b << 8))


def check_delay_ens_constants(consts: dict[str, object]) -> dict[str, int]:
    """Verify `fw_delay_ens.rs` constants and amount law match `tools/fx_delay_ens.py`."""
    bad = 0
    if consts["mod2_type"] != fx_delay_ens.MOD2_TYPE:
        bad += 1
    rate = consts["rate"]
    hi = consts["amount_at_zero"]
    lo = consts["amount_at_full"]
    assert isinstance(rate, tuple) and isinstance(hi, tuple) and isinstance(lo, tuple)
    checked_fb = 0
    bad_fb = 0
    for i, delay_type in enumerate((2, 3)):
        v_rate, v_hi, v_lo = fx_delay_ens.VARIANTS[delay_type]
        if (rate[i], hi[i], lo[i]) != (v_rate, v_hi, v_lo):
            bad += 1
        for fb in range(128):
            checked_fb += 1
            if rust_delay_ens_amount(hi[i], lo[i], fb) != fx_delay_ens.amount(delay_type, fb):
                bad_fb += 1
    return {"const_bad": bad, "fb_checked": checked_fb, "fb_bad": bad_fb}


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--code", type=Path, help="Optional OS v1.66 bank0_CODE.bin")
    ap.add_argument("--core1", type=Path, help="Optional FX core1_sram.bin")
    ap.add_argument("--core2", type=Path, help="Optional FX core2_sram.bin")
    ns = ap.parse_args(argv)

    failed = 0
    rm_tab = parse_rm_rate_128()
    lo_w, hi_w = parse_mod1_rate_endpoints()
    ep_ok = (lo_w, hi_w) == (rm_tab[0], rm_tab[127])
    lo_hz = lo_w * FIRMWARE_FRAME_RATE_HZ / (1 << 32)
    hi_hz = hi_w * FIRMWARE_FRAME_RATE_HZ / (1 << 32)
    print(
        f"mod1_rate endpoints: {lo_w:#x} ({lo_hz:.6f} Hz) .. {hi_w:#x} ({hi_hz:.6f} Hz), "
        f"ratio={hi_w / lo_w:.4f}x, match RM_RATE_128[0/127]={ep_ok}"
    )
    failed += not ep_ok

    dense = check_mod1_rate_dense(rm_tab)
    print(
        f"fx-mod1-dense RM (type 4, v>=2): {dense['rm_dense_checked']} checked, "
        f"{dense['rm_dense_bad']} diffs"
    )
    print(
        f"fx-mod1-dense LFO (type 0, v>=2): {dense['lfo_dense_checked']} checked, "
        f"{dense['lfo_dense_bad']} diffs "
        f"(law {LFO_RATE_BASE * FIRMWARE_FRAME_RATE_HZ / (1 << 33):.4f}.."
        f"{(LFO_RATE_BASE + 127 * LFO_RATE_STEP) * FIRMWARE_FRAME_RATE_HZ / (1 << 33):.4f} Hz "
        "at F/2)"
    )
    failed += dense["rm_dense_bad"] + dense["lfo_dense_bad"]

    if ns.code and ns.code.is_file():
        code_bad = check_rm_table_in_code(rm_tab, ns.code.read_bytes())
        print(
            f"bank0_CODE.bin RM_RATE_128 @ {RM_TABLE_CODE_OFFSET_V166:#x}: "
            f"128 checked, {code_bad} diffs"
        )
        failed += code_bad
    else:
        print("bank0_CODE.bin: skipped (not provided or absent)")

    ens_consts = parse_delay_ens_constants()
    ens_res = check_delay_ens_constants(ens_consts)
    print(
        f"fw_delay_ens constants: {ens_res['const_bad']} diffs; "
        f"amount law: {ens_res['fb_checked']} checked, {ens_res['fb_bad']} diffs"
    )
    failed += ens_res["const_bad"] + ens_res["fb_bad"]

    if ns.core1 and ns.core2 and ns.core1.is_file() and ns.core2.is_file():
        c1, c2 = ns.core1.read_bytes(), ns.core2.read_bytes()
        differ = fx_delay_ens.code_differences(c1, c2)
        same = fx_delay_ens.same_table(c1, c2)
        ok = differ == [fx_delay_ens.TABLE_PARCEL] and same
        where = ", ".join(f"{pc:#x}" for pc in differ)
        print(
            f"fx_delay_ens SRAM: {fx_delay_ens.LENGTH} parcels, {len(differ)} differ at {where}; "
            f"same table: {same}"
        )
        failed += not ok
    else:
        print("fx_delay_ens SRAM: skipped (not provided or absent)")

    return 1 if failed else 0


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
