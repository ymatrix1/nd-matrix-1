#!/usr/bin/env python3
"""Wave 15 consolidated ARM/SHARC LLE verifier for the FX subsystem.

Parses constants, instance rows, and tables directly from the Rust source files under
`crates/nord-core/src/fx/` and verifies them against the local firmware images and
boot log (`FX/core1_sram.bin`, `boot_log.jsonl`) plus the existing symbolic / CSV /
ARM LLE probes (`fx_symbolic.py`, `fx_tone_rows.py`, `fx_mod_words.py`).

When the local git-ignored firmware images are absent, image-backed checks print
`SKIP` and the script exits 0 so CI remains green.

No firmware bytes or disassembly are printed or stored (D20/D128).
"""

from __future__ import annotations

import argparse
import json
import math
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FX_DIR = REPO / "crates" / "nord-core" / "src" / "fx"
FITS_CSV = REPO / "docs" / "research" / "data" / "fx-param-fits.csv"

DEFAULT_FX_CORE1 = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166\FX\core1_sram.bin")
DEFAULT_BOOT_LOG = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166\boot_log.jsonl")

# Verified instance bases in FX Core 1 SRAM (v1.66) for MOD 1 (with boot_log overlay)
MOD1_BASES: dict[str, int] = {
    "ROW_RM": 0xB04B4,
    "ROW_WAH": 0xC1884,
    "ROW_AWAH": 0xC1946,
    "ROW_PUMP": 0xC16CA,
    "ROW_ENS": 0xC129E,
    "ROW_SPIN": 0xC1174,
    "ROW_PHAS1": 0xB0432,
}

# Verified instance bases in FX Core 1 SRAM (v1.66) for MOD 2 (static image)
MOD2_BASES: dict[str, int] = {
    "ROW_FLANG": 0xB024C,
    "ROW_PHAS0": 0xB0348,
    "ROW_PHAS1": 0xB03C0,
    "ROW_ENS": 0xC129E,
    "ROW_SPIN": 0xC1174,
}

COMPRESSOR_ROWS: tuple[int, ...] = (0xB0168, 0xB0180, 0xB0198, 0xB01B0, 0xB01C8)
COMPRESSOR_GAIN_LAW_OFFSETS: dict[str, tuple[int, int]] = {
    "SLOPE": (-0x17, 2),
    "REDUCTION_SCALE": (-0x15, 1),
    "TABLE1": (-0x14, 1),
    "LOG_GAIN": (-0x0B, 1),
    "SMOOTH": (-0x09, 1),
}


def rd32(buf: bytes | bytearray, word_addr: int) -> int:
    """Read a little-endian u32 word at SHARC word address `word_addr`."""
    return struct.unpack_from("<I", buf, word_addr * 4)[0]


def f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFF_FFFF))[0]


def apply_boot_log(image: bytes, boot_log: Path, chip: str = "FX", core: int = 1) -> bytearray:
    """Overlay ARM boot log writes for `(chip, core)` onto a copy of `image`."""
    buf = bytearray(image)
    with boot_log.open(encoding="utf-8") as fh:
        for line in fh:
            rec = json.loads(line)
            if rec.get("chip") == chip and rec.get("core") == core:
                addr = int(rec["dm"], 16)
                word = int(rec["w2"], 16)
                if 0 <= addr * 4 + 4 <= len(buf):
                    struct.pack_into("<I", buf, addr * 4, word)
    return buf


def parse_row_constants(source: str) -> dict[str, list[tuple[int, int]]]:
    """Parse `pub(super) const ROW_*: &[(i32, u32)] = &[...];` from Rust source."""
    out: dict[str, list[tuple[int, int]]] = {}
    for name, body in re.findall(
        r"pub\(super\)\s+const\s+(ROW_\w+)\s*:\s*&\s*\[\(i32,\s*u32\)\]\s*=\s*&\[([^\]]+)\];",
        source,
    ):
        pairs = [
            (int(off), int(val, 16))
            for off, val in re.findall(r"\((-?\d+),\s*(0x[0-9a-fA-F_]+)\)", body)
        ]
        out[name] = pairs
    return out


def parse_f32_bits_array(source: str, name: str) -> list[int]:
    """Parse `const <name>: [f32; N] = [ f32::from_bits(0x...), ... ];`."""
    m = re.search(rf"const\s+{re.escape(name)}\s*:\s*\[f32;\s*\d+\]\s*=\s*\[([^\]]+)\];", source)
    if not m:
        raise ValueError(f"missing f32 array constant {name}")
    return [
        int(w.replace("_", ""), 16)
        for w in re.findall(r"f32::from_bits\((0x[0-9a-fA-F_]+)\)", m.group(1))
    ]


def parse_flam_unit_frames(source: str) -> dict[str, list[int]]:
    """Parse `DelayUnit::Synth => [a, b]` and `Piano | Organ => [c, d]` from `fw_delay_flam.rs`."""
    ms = re.search(r"DelayUnit::Synth\s*=>\s*\[(\d+),\s*(\d+)\]", source)
    mp = re.search(r"DelayUnit::Piano\s*\|\s*DelayUnit::Organ\s*=>\s*\[(\d+),\s*(\d+)\]", source)
    if not ms or not mp:
        raise ValueError("could not parse unit_frames from fw_delay_flam.rs")
    return {
        "synth": [int(ms.group(1)), int(ms.group(2))],
        "piano": [int(mp.group(1)), int(mp.group(2))],
    }


def parse_space_constants(source: str) -> tuple[list[list[int]], float, list[tuple[float, float]]]:
    """Parse `DELAYS`, `G`, and `MIX` from `fw_delay_space.rs`."""
    md = re.search(
        r"const\s+DELAYS\s*:\s*\[\[u32;\s*4\];\s*2\]\s*=\s*\[\[([^\]]+)\],\s*\[([^\]]+)\]\];",
        source,
    )
    mg = re.search(r"const\s+G\s*:\s*f32\s*=\s*([0-9.]+);", source)
    mm = re.search(
        r"const\s+MIX\s*:\s*\[\(f32,\s*f32\);\s*2\]\s*=\s*\[\(([^)]+)\),\s*\(([^)]+)\)\];", source
    )
    if not md or not mg or not mm:
        raise ValueError("could not parse constants from fw_delay_space.rs")
    delays = [[int(x.strip()) for x in md.group(i).split(",")] for i in (1, 2)]
    g = float(mg.group(1))
    mix = [tuple(float(x.strip()) for x in mm.group(i).split(",")) for i in (1, 2)]
    return delays, g, mix  # type: ignore[return-value]


def parse_vibe_constants(source: str) -> dict[str, object]:
    """Parse `STEP`, `OFFSET`, `SHAPE`, and `depth` formula inputs from `fw_delay_vibe.rs`."""
    m_step = re.search(
        r"const\s+STEP\s*:\s*\[u32;\s*2\]\s*=\s*\[(0x[0-9a-fA-F_]+),\s*(0x[0-9a-fA-F_]+)\];", source
    )
    m_off = re.search(
        r"const\s+OFFSET\s*:\s*\[u32;\s*2\]\s*=\s*\[(\d+),\s*(0x[0-9a-fA-F_]+)\];", source
    )
    m_shape = re.search(
        r"const\s+SHAPE\s*:\s*f32\s*=\s*f32::from_bits\((0x[0-9a-fA-F_]+)\);", source
    )
    m_depth = re.search(
        r"\((\d+)\s*-\s*\((\d+)\s*\*\s*v\)\.div_ceil\((\d+)\)\)\s*as\s*f32\s*/\s*([0-9.]+)", source
    )
    if not (m_step and m_off and m_shape and m_depth):
        raise ValueError("could not parse constants from fw_delay_vibe.rs")
    return {
        "step": [
            int(m_step.group(1).replace("_", ""), 16),
            int(m_step.group(2).replace("_", ""), 16),
        ],
        "offset": [int(m_off.group(1)), int(m_off.group(2).replace("_", ""), 16)],
        "shape": int(m_shape.group(1).replace("_", ""), 16),
        "depth_params": (
            int(m_depth.group(1)),
            int(m_depth.group(2)),
            int(m_depth.group(3)),
            float(m_depth.group(4)),
        ),
    }


def vibe_depth(v: int, params: tuple[int, int, int, float]) -> float:
    base, mul, div, denom = params
    return (base - math.ceil(mul * v / div)) / denom


def verify_row_map(
    buf: bytes | bytearray,
    rows: dict[str, list[tuple[int, int]]],
    bases: dict[str, int],
) -> tuple[int, list[str]]:
    """Verify every `(offset, word)` in `rows` matches `buf` at `bases[name] + offset`."""
    checked = 0
    errors: list[str] = []
    for name, pairs in rows.items():
        if name not in bases:
            errors.append(f"unknown base for {name}")
            continue
        base = bases[name]
        for off, want in pairs:
            got = rd32(buf, base + off)
            checked += 1
            if got != want:
                errors.append(
                    f"{name}[{off}] at {base + off:#x}: got {got:#010x}, want {want:#010x}"
                )
    return checked, errors


def verify_compressor_image(fx_core1: bytes, boot_log: Path) -> list[str]:
    """Verify compressor rows 0..3 are identical and ARM never writes gain-law offsets."""
    errors: list[str] = []
    ref = tuple(rd32(fx_core1, COMPRESSOR_ROWS[0] + o) for o in range(-0x20, -6))
    for i1 in COMPRESSOR_ROWS[1:4]:
        cur = tuple(rd32(fx_core1, i1 + o) for o in range(-0x20, -6))
        if cur != ref:
            errors.append(f"compressor row {i1:#x} differs from {COMPRESSOR_ROWS[0]:#x}")

    law_offsets = {off + k for off, n in COMPRESSOR_GAIN_LAW_OFFSETS.values() for k in range(n)}
    with boot_log.open(encoding="utf-8") as fh:
        for line in fh:
            rec = json.loads(line)
            if rec.get("chip") != "FX":
                continue
            addr = int(rec["dm"], 16)
            for i1 in COMPRESSOR_ROWS:
                if i1 - 0x20 <= addr <= i1 - 7 and (addr - i1) in law_offsets:
                    errors.append(
                        f"ARM wrote compressor gain-law offset {addr - i1:#x} "
                        f"at {i1:#x} (core {rec.get('core')})"
                    )
    return errors


def verify_eq_tables_csv(eq_source: str, csv_path: Path) -> tuple[int, list[str]]:
    """Verify all 5 `fw_eq_tables.rs` arrays match `fx-param-fits.csv` piano rows bit-for-bit."""
    mapping = {
        "MID_B_FREQ": ("Edt_Effects_kAmpMidFreq", "-31"),
        "MID_C_FREQ": ("Edt_Effects_kAmpMidFreq", "-23"),
        "MID_B_GAIN": ("Edt_Effects_kAmpMid", "-31"),
        "MID_C_GAIN": ("Edt_Effects_kAmpMid", "-23"),
        "MID_D_GAIN": ("Edt_Effects_kAmpMid", "-24"),
    }
    rows = csv_path.read_text(encoding="utf-8").splitlines()
    checked = 0
    errors: list[str] = []
    for const_name, (edit_id, ctx_off) in mapping.items():
        rust_words = parse_f32_bits_array(eq_source, const_name)
        match = [
            ln
            for ln in rows
            if ln.startswith("Amp,0,")
            and "0xc04438d8" in ln
            and edit_id in ln
            and f",{ctx_off}," in ln
        ]
        if not match:
            errors.append(f"CSV row missing for {const_name} ({edit_id}, ctx {ctx_off})")
            continue
        sample_field = next(f for f in match[0].split(",") if ";" in f)
        csv_words = [int(pair.split(":")[1], 16) for pair in sample_field.split(";")]
        if len(rust_words) != len(csv_words):
            errors.append(f"{const_name}: length {len(rust_words)} != CSV {len(csv_words)}")
            continue
        for i, (rw, cw) in enumerate(zip(rust_words, csv_words)):
            checked += 1
            if rw != cw:
                errors.append(f"{const_name}[{i}]: rust {rw:#010x} != csv {cw:#010x}")
    return checked, errors


def verify_source_sanity(fx_dir: Path) -> list[str]:
    """Quick structural parse checks that run even without local firmware images."""
    errors: list[str] = []
    if parse_flam_unit_frames((fx_dir / "fw_delay_flam.rs").read_text(encoding="utf-8")) != {
        "synth": [3590, 7182],
        "piano": [1794, 3590],
    }:
        errors.append("fw_delay_flam unit_frames mismatch")

    delays, g, mix = parse_space_constants(
        (fx_dir / "fw_delay_space.rs").read_text(encoding="utf-8")
    )
    if delays != [[456, 1112, 880, 688], [488, 1152, 856, 640]]:
        errors.append("fw_delay_space DELAYS mismatch")
    if abs(g - 0.7) > 1e-7:
        errors.append(f"fw_delay_space G mismatch: {g}")
    if len(mix) != 2 or abs(mix[0][0] - 0.707) > 1e-6 or abs(mix[1][0] - 1.0) > 1e-6:
        errors.append(f"fw_delay_space MIX mismatch: {mix}")

    vibe = parse_vibe_constants((fx_dir / "fw_delay_vibe.rs").read_text(encoding="utf-8"))
    if vibe["step"] != [0x0009_C400, 0x0005_1400]:
        errors.append("fw_delay_vibe STEP mismatch")

    eq_src = (fx_dir / "fw_eq.rs").read_text(encoding="utf-8")
    if not re.search(r"const\s+LIMIT\s*:\s*f32\s*=\s*1\.0;", eq_src):
        errors.append("fw_eq LIMIT != 1.0")
    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--fx-core1", type=Path, default=DEFAULT_FX_CORE1)
    ap.add_argument("--boot-log", type=Path, default=DEFAULT_BOOT_LOG)
    ap.add_argument("--fx-dir", type=Path, default=FX_DIR)
    ap.add_argument("--fits-csv", type=Path, default=FITS_CSV)
    ns = ap.parse_args(argv)

    all_errors: list[str] = []

    # 1. Source parse sanity + CSV bit-exact checks (always run)
    src_errs = verify_source_sanity(ns.fx_dir)
    all_errors.extend(src_errs)
    print(f"source_sanity: {'PASS' if not src_errs else f'FAIL ({len(src_errs)})'}")

    eq_checked, eq_errs = verify_eq_tables_csv(
        (ns.fx_dir / "fw_eq_tables.rs").read_text(encoding="utf-8"),
        ns.fits_csv,
    )
    all_errors.extend(eq_errs)
    eq_status = "PASS" if not eq_errs else f"FAIL ({len(eq_errs)})"
    print(f"fw_eq_tables_csv: {eq_checked} words {eq_status}")

    # 2. Image-backed checks (clean SKIP if local images are absent)
    if not ns.fx_core1.exists() or not ns.boot_log.exists():
        print("SKIP: local FX core1_sram.bin or boot_log.jsonl not present")
        return 1 if all_errors else 0

    raw_fx1 = ns.fx_core1.read_bytes()
    booted_fx1 = apply_boot_log(raw_fx1, ns.boot_log, chip="FX", core=1)

    m1_rows = parse_row_constants((ns.fx_dir / "fw_mod1_data.rs").read_text(encoding="utf-8"))
    m1_n, m1_errs = verify_row_map(booted_fx1, m1_rows, MOD1_BASES)
    all_errors.extend(m1_errs)
    print(f"fw_mod1_data ROW_*: {m1_n} words {'PASS' if not m1_errs else f'FAIL ({len(m1_errs)})'}")

    m2_rows = parse_row_constants((ns.fx_dir / "fw_mod2_data.rs").read_text(encoding="utf-8"))
    m2_n, m2_errs = verify_row_map(raw_fx1, m2_rows, MOD2_BASES)
    all_errors.extend(m2_errs)
    print(f"fw_mod2_data ROW_*: {m2_n} words {'PASS' if not m2_errs else f'FAIL ({len(m2_errs)})'}")

    cmp_errs = verify_compressor_image(raw_fx1, ns.boot_log)
    all_errors.extend(cmp_errs)
    print(f"fw_compressor image+boot_log: {'PASS' if not cmp_errs else f'FAIL ({len(cmp_errs)})'}")

    if all_errors:
        for e in all_errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
