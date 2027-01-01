#!/usr/bin/env python3
"""Verify constants and laws in `fx/fw_delay_chorus.rs`, `fx/fw_delay_sync.rs`, and
`fx/fw_eq_words.rs` against committed repo data and optional local firmware images
(zero firmware bytes or disassembly embedded, D20/D128).

Checks (always run, using committed repo data):
- Parses `RATE`, `AMOUNT_AT_ZERO`, `AMOUNT_AT_FULL` directly from `fw_delay_chorus.rs` and
  compares them and the `amount` law across all 128 feedback values for both variants against
  `tools/fx_delay_chorus.py`.
- Parses `DIVISION` and `RATIO_BITS` directly from `fw_delay_sync.rs` and checks their FNV-1a
  64-bit hashes against `docs/research/data/fx-verified-words.csv`.
- Parses `SMOOTH_K` directly from `fw_eq_words.rs` and checks `shelf_gain`, `shelf_pole_of`,
  `bass_smoother_of`, and `mid_law` against the committed 13-count piano, synth, and organ
  sweeps in `docs/research/data/fx-param-fits.csv`.

Optional checks (skipped when flags are omitted; fail if an explicit flag points to a missing file):
- `--code bank0_CODE.bin`: verifies `DIVISION` (128 `u32_le` at `0xC02B8B40 + 0xCC0`),
  `RATIO_BITS` (17 `u32_le` at `0xC02B8B40 + 0xEC0`), ARM `BL` calls to `d2f` (`0xC025D11C`)
  and `f2d` (`0xC025CA38`) in handler `0xC010C514` branch `0xC010C828`, literal pool reference
  to `0xC02B8B40`, and `SMOOTH_K` occurrences in `bank0_CODE.bin`.
- `--core1 core1_sram.bin --core2 core2_sram.bin`: verifies the Mod 2 `CHOR` routine
  (core 1 `0x123798` vs core 2 `0x122E24`, 339 parcels) matches byte-for-byte, reports
  `CHOR_VAR` relocation diffs (core 1 `0x1238EB` vs core 2 `0x122F77`, 339 parcels), and
  counts `SMOOTH_K` occurrences in each FX core SRAM.

Usage:
    uv run python tools/verify_fx_chorus_sync_eq.py
    uv run python tools/verify_fx_chorus_sync_eq.py \
        --code target/fw_unpacked/bank0_CODE.bin \
        --core1 .reference/lle166/FX/core1_sram.bin \
        --core2 .reference/lle166/FX/core2_sram.bin
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import fx_delay_chorus

ROOT = Path(__file__).resolve().parents[1]
FW_DELAY_CHORUS_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_chorus.rs"
FW_DELAY_SYNC_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_sync.rs"
FW_EQ_WORDS_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_eq_words.rs"
FX_VERIFIED_CSV = ROOT / "docs" / "research" / "data" / "fx-verified-words.csv"
FX_PARAM_FITS_CSV = ROOT / "docs" / "research" / "data" / "fx-param-fits.csv"

#: OS v1.66 ARM VA base and sync table offsets.
ARM_VA_BASE = 0xC000_0000
SYNC_TABLE_BASE_VA = 0xC02B_8B40
SYNC_DIV_OFFSET = (SYNC_TABLE_BASE_VA - ARM_VA_BASE) + 0xCC0
SYNC_RATIO_OFFSET = (SYNC_TABLE_BASE_VA - ARM_VA_BASE) + 0xEC0
SYNC_HANDLER_START_VA = 0xC010_C514
SYNC_HANDLER_END_VA = 0xC010_CA00
D2F_VA = 0xC025_D11C
F2D_VA = 0xC025_CA38
EXPECTED_D2F_BL_VA = 0xC010_C894
EXPECTED_F2D_BL_VA = 0xC010_C898
EXPECTED_POOL_REF_VA = 0xC010_C940

#: FX SRAM parcel addresses (16-bit parcels -> byte offset = pc * 2).
CHOR_CORE1_PC = 0x123798
CHOR_CORE2_PC = 0x122E24
CHOR_VAR_CORE1_PC = 0x1238EB
CHOR_VAR_CORE2_PC = 0x122F77
CHOR_LEN_PARCELS = CHOR_VAR_CORE1_PC - CHOR_CORE1_PC
CHOR_VAR_LEN_PARCELS = 0x123A3E - CHOR_VAR_CORE1_PC

#: FNV-1a 64-bit constants.
FNV_OFFSET = 0xCBF2_9CE4_8422_2325
FNV_PRIME = 0x0000_0100_0000_01B3
FNV_MASK = (1 << 64) - 1


def fnv1a_64(data: bytes) -> int:
    """Compute FNV-1a 64-bit hash."""
    h = FNV_OFFSET
    for b in data:
        h ^= b
        h = (h * FNV_PRIME) & FNV_MASK
    return h


def f32(word: int) -> float:
    """Unpack an IEEE-754 little-endian `u32` bit pattern as a Python float."""
    return struct.unpack("<f", struct.pack("<I", word))[0]


def parse_delay_chorus_constants(path: Path = FW_DELAY_CHORUS_RS) -> dict[str, object]:
    """Parse `RATE`, `AMOUNT_AT_ZERO`, and `AMOUNT_AT_FULL` directly from `fw_delay_chorus.rs`."""
    src = path.read_text(encoding="utf-8")
    m_rate = re.search(r"const RATE:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(\d+)\];", src)
    m_hi = re.search(r"const AMOUNT_AT_ZERO:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(\d+)\];", src)
    m_lo = re.search(r"const AMOUNT_AT_FULL:\s*u32\s*=\s*(\d+);", src)
    if not all((m_rate, m_hi, m_lo)):
        raise ValueError(f"missing constants in {path}")
    assert m_rate and m_hi and m_lo
    return {
        "rate": (int(m_rate.group(1)), int(m_rate.group(2))),
        "amount_at_zero": (int(m_hi.group(1)), int(m_hi.group(2))),
        "amount_at_full": int(m_lo.group(1)),
    }


def rust_delay_chorus_amount(hi: int, lo: int, fb: int) -> int:
    """Mirror `fw_delay_chorus::amount` using integer ceil division."""
    return hi - ((hi - lo) * fb + 126) // 127


def check_delay_chorus_constants(consts: dict[str, object]) -> dict[str, int]:
    """Compare parsed `fw_delay_chorus.rs` constants and amount law with `fx_delay_chorus.py`."""
    rate = consts["rate"]
    hi = consts["amount_at_zero"]
    lo = consts["amount_at_full"]
    assert isinstance(rate, tuple) and isinstance(hi, tuple) and isinstance(lo, int)
    const_bad = 0
    if lo != fx_delay_chorus.AMOUNT_AT_FULL:
        const_bad += 1
    fb_checked = 0
    fb_bad = 0
    for i, delay_type in enumerate((6, 7)):
        _, v_rate, v_hi = fx_delay_chorus.VARIANTS[delay_type]
        if (rate[i], hi[i]) != (v_rate, v_hi):
            const_bad += 1
        for fb in range(128):
            fb_checked += 1
            if rust_delay_chorus_amount(hi[i], lo, fb) != fx_delay_chorus.amount(delay_type, fb):
                fb_bad += 1
    return {"const_bad": const_bad, "fb_checked": fb_checked, "fb_bad": fb_bad}


def parse_delay_sync_tables(path: Path = FW_DELAY_SYNC_RS) -> tuple[list[int], list[int]]:
    """Parse `DIVISION` (128 `u8`) and `RATIO_BITS` (17 `u32`) directly from `fw_delay_sync.rs`."""
    src = path.read_text(encoding="utf-8")
    m_div = re.search(r"const DIVISION:\s*\[u8;\s*128\]\s*=\s*\[(.*?)\];", src, re.S)
    m_rat = re.search(r"const RATIO_BITS:\s*\[u32;\s*17\]\s*=\s*\[(.*?)\];", src, re.S)
    if not m_div or not m_rat:
        raise ValueError(f"missing DIVISION or RATIO_BITS in {path}")
    divs = [int(x) for x in re.findall(r"\d+", m_div.group(1))]
    rats = [int(x.replace("_", ""), 16) for x in re.findall(r"0x[0-9a-fA-F_]+", m_rat.group(1))]
    if len(divs) != 128:
        raise ValueError(f"expected 128 DIVISION entries, got {len(divs)}")
    if len(rats) != 17:
        raise ValueError(f"expected 17 RATIO_BITS entries, got {len(rats)}")
    return divs, rats


def check_sync_hashes(
    divs: list[int], rats: list[int], csv_path: Path = FX_VERIFIED_CSV
) -> dict[str, bool]:
    """Compare FNV-1a 64-bit hashes of `DIVISION`/`RATIO_BITS` against `fx-verified-words.csv`."""
    want: dict[str, int] = {}
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["name"] in ("sync_division_fnv", "sync_ratio_fnv"):
                want[row["name"]] = int(row["value"], 16)
    got_div = fnv1a_64(b"".join(struct.pack("<I", d) for d in divs))
    got_rat = fnv1a_64(b"".join(struct.pack("<I", w) for w in rats))
    return {
        "division_ok": got_div == want.get("sync_division_fnv"),
        "ratio_ok": got_rat == want.get("sync_ratio_fnv"),
    }


def find_arm_bl(code: bytes, start_va: int, end_va: int, target_va: int) -> list[int]:
    """Return VAs of ARM32 `BL` instructions in `[start_va, end_va)` targeting `target_va`."""
    hits: list[int] = []
    for va in range(start_va, end_va, 4):
        off = va - ARM_VA_BASE
        insn = struct.unpack_from("<I", code, off)[0]
        if (insn & 0x0F00_0000) == 0x0B00_0000:
            imm = insn & 0x00FF_FFFF
            if imm & 0x80_0000:
                imm -= 0x100_0000
            if va + 8 + (imm << 2) == target_va:
                hits.append(va)
    return hits


def check_sync_in_code(divs: list[int], rats: list[int], code: bytes) -> dict[str, object]:
    """Verify `DIVISION`, `RATIO_BITS`, and `d2f`/`f2d` round-trip in `bank0_CODE.bin` (v1.66)."""
    fw_divs = struct.unpack_from("<128I", code, SYNC_DIV_OFFSET)
    fw_rats = struct.unpack_from("<17I", code, SYNC_RATIO_OFFSET)
    div_diffs = sum(1 for a, b in zip(divs, fw_divs, strict=True) if a != b)
    rat_diffs = sum(1 for a, b in zip(rats, fw_rats, strict=True) if a != b)
    d2f_hits = find_arm_bl(code, SYNC_HANDLER_START_VA, SYNC_HANDLER_END_VA, D2F_VA)
    f2d_hits = find_arm_bl(code, SYNC_HANDLER_START_VA, SYNC_HANDLER_END_VA, F2D_VA)
    pool_word = struct.unpack_from("<I", code, EXPECTED_POOL_REF_VA - ARM_VA_BASE)[0]
    return {
        "div_diffs": div_diffs,
        "rat_diffs": rat_diffs,
        "d2f_ok": EXPECTED_D2F_BL_VA in d2f_hits,
        "f2d_ok": EXPECTED_F2D_BL_VA in f2d_hits,
        "pool_ok": pool_word == SYNC_TABLE_BASE_VA,
    }


def parse_eq_smooth_k(path: Path = FW_EQ_WORDS_RS) -> int:
    """Parse `SMOOTH_K` bit pattern directly from `fw_eq_words.rs`."""
    src = path.read_text(encoding="utf-8")
    m = re.search(r"const SMOOTH_K:\s*f32\s*=\s*f32::from_bits\((0x[0-9a-fA-F_]+)\);", src)
    if not m:
        raise ValueError(f"SMOOTH_K not found in {path}")
    return int(m.group(1).replace("_", ""), 16)


def shelf_gain(c: float) -> float:
    """Mirror `fw_eq_words::shelf_gain`."""
    c = max(-60.0, min(60.0, c))
    exp = c if c < 0.0 else c * 63.0 / 64.0
    return 10.0 ** (exp / 80.0) - 1.0


def shelf_pole_of(e0: float, c: float) -> float:
    """Mirror `fw_eq_words::shelf_pole_of`."""
    c = max(-60.0, min(60.0, c))
    if c >= 0.0:
        return e0
    p = -e0
    k = (10.0 ** (-c / 80.0) - 1.0) * (1.0 + p) / 2.0
    return -(p + k) / (1.0 + k)


def bass_smoother_of(a0: float, c: float) -> float:
    """Mirror `fw_eq_words::bass_smoother_of`."""
    c = max(-60.0, min(60.0, c))
    if c >= 0.0:
        return a0
    fb = 10.0 ** (-c / 80.0) - 1.0
    return a0 * (1.0 + fb) / (1.0 + fb * a0 / 2.0)


def mid_law(bf: float, cf: float, c: float) -> tuple[float, float, float]:
    """Mirror `fw_eq_words::mid_law`."""
    f = shelf_gain(c)
    if f >= 0.0:
        return bf, cf, f * cf
    g = 1.0 + f
    r = 1.0 / math.sqrt(1.0 + bf * cf * (1.0 / g - 1.0))
    cc = r * cf / g
    return r * bf, cc, f * cc


def _parse_samples(spec: str) -> dict[int, int]:
    out: dict[int, int] = {}
    for part in spec.split(";"):
        k, v = part.split(":")
        out[int(k)] = int(v, 16)
    return out


def check_eq_laws_csv(csv_path: Path = FX_PARAM_FITS_CSV) -> dict[str, dict[str, float]]:
    """Verify `shelf_gain`, `shelf_pole_of`, `bass_smoother_of`, and `mid_law` against
    `docs/research/data/fx-param-fits.csv` for piano, synth, and organ units.
    """
    with csv_path.open(encoding="utf-8") as f:
        rows = list(csv.DictReader(f))
    specs = (
        ("piano", "0xc04438d8", "2", -32, -20, -27, -28, -31, -23, -24),
        ("synth", "0xc04438d8", "2", -32, -20, -27, -28, -31, -23, -24),
        ("organ", "0xc02bb2c4", "1", -14, -2, -9, -10, -13, -5, -6),
    )
    results: dict[str, dict[str, float]] = {}
    for kind, lst, entry, cb_f, cb_a, ct_f, ct_e, cm_b, cm_c, cm_d in specs:
        by_key = {
            (r["id"], int(r["ctx"])): _parse_samples(r["samples"])
            for r in rows
            if r["list"] == lst
            and r["entry"] == entry
            and r["type"] == "0"
            and kind in r["kinds"].split("+")
        }
        bass_f = by_key[("Edt_Effects_kAmpBass", cb_f)]
        bass_a = by_key[("Edt_Effects_kAmpBass", cb_a)]
        treb_f = by_key[("Edt_Effects_kAmpTreble", ct_f)]
        treb_e = by_key[("Edt_Effects_kAmpTreble", ct_e)]
        mid_b = by_key[("Edt_Effects_kAmpMid", cm_b)]
        mid_c = by_key[("Edt_Effects_kAmpMid", cm_c)]
        mid_d = by_key[("Edt_Effects_kAmpMid", cm_d)]

        err_a = max(abs(shelf_gain(k) - f32(w)) for k, w in bass_f.items())
        err_f = max(abs(shelf_gain(k) - f32(w)) for k, w in treb_f.items())
        err_sm = max(abs(bass_smoother_of(f32(bass_a[0]), k) - f32(w)) for k, w in bass_a.items())
        err_e = max(abs(shelf_pole_of(f32(treb_e[0]), k) - f32(w)) for k, w in treb_e.items())
        bf, cf = f32(mid_b[0]), f32(mid_c[0])
        err_mb = err_mc = err_md = 0.0
        for k in mid_b:
            pb, pc, pd = mid_law(bf, cf, k)
            wb, wc, wd = f32(mid_b[k]), f32(mid_c[k]), f32(mid_d[k])
            err_mb = max(err_mb, abs(pb / wb - 1.0))
            err_mc = max(err_mc, abs(pc / wc - 1.0))
            if abs(wd) > 1e-6:
                err_md = max(err_md, abs(pd / wd - 1.0))
        results[kind] = {
            "shelf_gain_abs": max(err_a, err_f),
            "bass_smoother_abs": err_sm,
            "shelf_pole_abs": err_e,
            "mid_b_rel": err_mb,
            "mid_c_rel": err_mc,
            "mid_d_rel": err_md,
            "counts": float(len(mid_b)),
        }
    return results


def compare_sram_parcels(c1: bytes, c2: bytes, pc1: int, pc2: int, n_parcels: int) -> list[int]:
    """Return parcel offsets where `c1[pc1..]` and `c2[pc2..]` differ over `n_parcels`."""
    a = c1[pc1 * 2 : (pc1 + n_parcels) * 2]
    b = c2[pc2 * 2 : (pc2 + n_parcels) * 2]
    return [i // 2 for i in range(0, min(len(a), len(b)), 2) if a[i : i + 2] != b[i : i + 2]]


def count_u32_le(buf: bytes, word: int) -> int:
    """Count little-endian `u32` occurrences of `word` in `buf`."""
    needle = struct.pack("<I", word)
    count = 0
    pos = 0
    while (idx := buf.find(needle, pos)) != -1:
        count += 1
        pos = idx + 1
    return count


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--code", type=Path, help="Optional OS v1.66 bank0_CODE.bin")
    ap.add_argument("--core1", type=Path, help="Optional FX core1_sram.bin")
    ap.add_argument("--core2", type=Path, help="Optional FX core2_sram.bin")
    ns = ap.parse_args(argv)

    for label, p in (("--code", ns.code), ("--core1", ns.core1), ("--core2", ns.core2)):
        if p is not None and not p.is_file():
            print(f"error: {label} file not found: {p}", file=sys.stderr)
            return 2

    failed = 0

    chor_consts = parse_delay_chorus_constants()
    chor_res = check_delay_chorus_constants(chor_consts)
    print(
        f"fw_delay_chorus constants: {chor_res['const_bad']} diffs; "
        f"amount law: {chor_res['fb_checked']} checked, {chor_res['fb_bad']} diffs"
    )
    failed += chor_res["const_bad"] + chor_res["fb_bad"]

    divs, rats = parse_delay_sync_tables()
    hashes = check_sync_hashes(divs, rats)
    print(
        f"fw_delay_sync FNV-1a vs fx-verified-words.csv: "
        f"DIVISION={hashes['division_ok']}, RATIO_BITS={hashes['ratio_ok']}"
    )
    failed += (not hashes["division_ok"]) + (not hashes["ratio_ok"])

    smooth_k = parse_eq_smooth_k()
    eq_res = check_eq_laws_csv()
    for kind, m in eq_res.items():
        ok = (
            m["shelf_gain_abs"] < 4e-4
            and m["shelf_pole_abs"] < 3e-5
            and m["bass_smoother_abs"] < 4e-6
            and m["mid_b_rel"] < 3e-3
            and m["mid_c_rel"] < 3e-3
            and m["mid_d_rel"] < 3e-3
        )
        print(
            f"fw_eq_words {kind} ({int(m['counts'])} counts): "
            f"shelf_gain={m['shelf_gain_abs']:.3e} shelf_pole={m['shelf_pole_abs']:.3e} "
            f"bass_smoother={m['bass_smoother_abs']:.3e} "
            f"mid B={m['mid_b_rel']:.4%} C={m['mid_c_rel']:.4%} D={m['mid_d_rel']:.4%} ok={ok}"
        )
        failed += not ok

    if ns.code is not None:
        code = ns.code.read_bytes()
        sync_code = check_sync_in_code(divs, rats, code)
        ok = (
            sync_code["div_diffs"] == 0
            and sync_code["rat_diffs"] == 0
            and bool(sync_code["d2f_ok"])
            and bool(sync_code["f2d_ok"])
            and bool(sync_code["pool_ok"])
        )
        print(
            f"bank0_CODE.bin sync: div_diffs={sync_code['div_diffs']}, "
            f"rat_diffs={sync_code['rat_diffs']}, d2f_bl={sync_code['d2f_ok']}, "
            f"f2d_bl={sync_code['f2d_ok']}, pool_ref={sync_code['pool_ok']}"
        )
        k_hits = count_u32_le(code, smooth_k)
        print(f"bank0_CODE.bin SMOOTH_K ({smooth_k:#x}): {k_hits} occurrences")
        failed += not ok
    else:
        print("bank0_CODE.bin: skipped (not provided)")

    if ns.core1 is not None and ns.core2 is not None:
        c1, c2 = ns.core1.read_bytes(), ns.core2.read_bytes()
        chor_diffs = compare_sram_parcels(c1, c2, CHOR_CORE1_PC, CHOR_CORE2_PC, CHOR_LEN_PARCELS)
        var_diffs = compare_sram_parcels(
            c1, c2, CHOR_VAR_CORE1_PC, CHOR_VAR_CORE2_PC, CHOR_VAR_LEN_PARCELS
        )
        print(
            f"FX SRAM CHOR ({CHOR_CORE1_PC:#x} vs {CHOR_CORE2_PC:#x}): "
            f"{CHOR_LEN_PARCELS} parcels, {len(chor_diffs)} diffs"
        )
        print(
            f"FX SRAM CHOR_VAR ({CHOR_VAR_CORE1_PC:#x} vs {CHOR_VAR_CORE2_PC:#x}): "
            f"{CHOR_VAR_LEN_PARCELS} parcels, {len(var_diffs)} diffs at {var_diffs}"
        )
        print(
            f"FX SRAM SMOOTH_K ({smooth_k:#x}): "
            f"core1={count_u32_le(c1, smooth_k)}, core2={count_u32_le(c2, smooth_k)}"
        )
        failed += bool(chor_diffs)
    else:
        print("FX SRAM: skipped (not provided)")

    return 1 if failed else 0


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
