#!/usr/bin/env python3
"""Verify provable FX delay and master-bus constants against committed data and local firmware.

Checks (zero raw firmware bytes or disassembly embedded, D20/D128):
  1. `docs/research/data/fx-delay-time.csv`: all 264 rows match `MAX_SAMPLES` (read from
     `fx/fw_delay_time.rs`),
     `min = 868` (~20.0 ms at 43,402.34375 Hz), `max = 61438` (~1.416 s).
  2. `docs/research/data/fx-compressor-row.csv`: all `firmware_row` entries record
     `level_delta_db == 0.0` and `null_depth_db <= -100.0` dB. This re-reads a recorded result:
     no row word and no compressor Rust code is checked.
  3. `docs/research/data/fx-verified-words.csv`: `master_clip`, `sync_division_fnv`,
     and `sync_ratio_fnv` agree with `crates/nord-core/src/fx/master.rs` and (when
     local `bank0_CODE.bin` / `core1_sram.bin` are supplied or present) with the
     actual OS v1.66 firmware images. The CC7 gate word is read from `engine/volume_smooth.rs`.

Usage:
    uv run python tools/verify_fx_delay_master.py \
        [--code target/fw_unpacked/bank0_CODE.bin] \
        [--core1-sram .reference/lle166/FX/core1_sram.bin]
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FX_VERIFIED_CSV = ROOT / "docs" / "research" / "data" / "fx-verified-words.csv"
DELAY_TIME_CSV = ROOT / "docs" / "research" / "data" / "fx-delay-time.csv"
COMP_ROW_CSV = ROOT / "docs" / "research" / "data" / "fx-compressor-row.csv"
MASTER_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "master.rs"
DELAY_TIME_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_time.rs"
VOLUME_SMOOTH_RS = ROOT / "crates" / "nord-core" / "src" / "engine" / "volume_smooth.rs"

ARM_CODE_BASE = 0xC000_0000
SYNC_DIV_ADDR = 0xC02B_8B40 + 0xCC0
SYNC_RATIO_ADDR = 0xC02B_8B40 + 0xEC0
FW_FRAME_RATE_HZ = 43_402.34375
SAMPLES_PER_MS = 43.402_339
MAX_DELAY_SAMPLES = 61_438.0
MIN_DELAY_SAMPLES = 868.0

MASTER_CLIP_OFFSET = 0x242644
MASTER_SMOOTH_WORD = 0x3F7E_B852
MASTER_SMOOTH_OFFSET = 0x2450A2


def fnv1a64(data: bytes) -> int:
    h = 0xCBF2_9CE4_8422_2325
    for b in data:
        h ^= b
        h = (h * 0x0000_0100_0000_01B3) & 0xFFFF_FFFF_FFFF_FFFF
    return h


def load_verified_words(csv_path: Path = FX_VERIFIED_CSV) -> dict[str, str]:
    with csv_path.open(newline="", encoding="utf-8") as f:
        return {row["name"]: row["value"] for row in csv.DictReader(f)}


def parse_master_clip_rs(rs_path: Path = MASTER_RS) -> int:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(
        r"pub const FIRMWARE_CLIP:\s*f32\s*=\s*f32::from_bits\((0x[0-9A-Fa-f_]+)\);", text
    )
    if not m:
        raise ValueError(f"FIRMWARE_CLIP constant not found in {rs_path}")
    return int(m.group(1).replace("_", ""), 16)


def parse_max_samples_rs(rs_path: Path = DELAY_TIME_RS) -> float:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(r"pub const MAX_SAMPLES:\s*f64\s*=\s*([0-9_.]+);", text)
    if not m:
        raise ValueError(f"MAX_SAMPLES constant not found in {rs_path}")
    return float(m.group(1).replace("_", ""))


def parse_cc7_pole_rs(rs_path: Path = VOLUME_SMOOTH_RS) -> int:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(r"const POLE:\s*f32\s*=\s*f32::from_bits\((0x[0-9A-Fa-f_]+)\);", text)
    if not m:
        raise ValueError(f"POLE constant not found in {rs_path}")
    return int(m.group(1).replace("_", ""), 16)


CC7_SMOOTH_WORD = parse_cc7_pole_rs()


def check_delay_time_csv(
    csv_path: Path = DELAY_TIME_CSV, rs_path: Path = DELAY_TIME_RS
) -> list[str]:
    errors: list[str] = []
    rust_max = parse_max_samples_rs(rs_path)
    if rust_max != MAX_DELAY_SAMPLES:
        errors.append(f"fw_delay_time.rs MAX_SAMPLES {rust_max} != {MAX_DELAY_SAMPLES}")
    with csv_path.open(newline="", encoding="utf-8") as f:
        rows = list(csv.DictReader(f))
    if len(rows) != 264:
        errors.append(f"fx-delay-time.csv row count {len(rows)} != 264")
    words = [struct.unpack("<f", struct.pack("<I", int(r["word"])))[0] for r in rows]
    lo, hi = min(words), max(words)
    if lo != MIN_DELAY_SAMPLES:
        errors.append(f"fx-delay-time.csv min {lo} != {MIN_DELAY_SAMPLES}")
    if hi != MAX_DELAY_SAMPLES:
        errors.append(f"fx-delay-time.csv max {hi} != {MAX_DELAY_SAMPLES}")
    top = {w for r, w in zip(rows, words, strict=True) if int(r["value"]) >= 16_256}
    bot = {w for r, w in zip(rows, words, strict=True) if int(r["value"]) <= 150}
    if top != {MIN_DELAY_SAMPLES}:
        errors.append(f"fx-delay-time.csv v>=16256 words {sorted(top)} != [{MIN_DELAY_SAMPLES}]")
    if bot != {MAX_DELAY_SAMPLES}:
        errors.append(f"fx-delay-time.csv v<=150 words {sorted(bot)} != [{MAX_DELAY_SAMPLES}]")
    max_s = hi / FW_FRAME_RATE_HZ
    min_ms = lo / SAMPLES_PER_MS
    if abs(min_ms - 20.0) > 0.01:
        errors.append(f"fx-delay-time.csv min_ms {min_ms:.6f} not ~20.0 ms")
    if abs(max_s - 1.416) > 0.001:
        errors.append(f"fx-delay-time.csv max_s {max_s:.6f} not ~1.416 s")
    return errors


def check_compressor_row_csv(csv_path: Path = COMP_ROW_CSV) -> list[str]:
    errors: list[str] = []
    with csv_path.open(newline="", encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f) if r["port_words"] == "firmware_row"]
    if len(rows) < 3:
        errors.append(f"fx-compressor-row.csv firmware_row count {len(rows)} < 3")
    for r in rows:
        delta = float(r["level_delta_db"])
        null_db = float(r["null_depth_db"])
        if delta != 0.0:
            errors.append(f"amount={r['amount']} level_delta_db={delta} != 0.0")
        if null_db > -100.0:
            errors.append(f"amount={r['amount']} null_depth_db={null_db} > -100.0 dB")
    return errors


def check_master_clip_constant(
    rs_path: Path = MASTER_RS, csv_path: Path = FX_VERIFIED_CSV
) -> list[str]:
    words = load_verified_words(csv_path)
    want = int(words["master_clip"], 16)
    got = parse_master_clip_rs(rs_path)
    if got != want:
        return [f"FIRMWARE_CLIP 0x{got:08X} != fx-verified-words master_clip 0x{want:08X}"]
    return []


def check_arm_sync_tables(code_path: Path, csv_path: Path = FX_VERIFIED_CSV) -> list[str]:
    errors: list[str] = []
    words = load_verified_words(csv_path)
    want_div = int(words["sync_division_fnv"], 16)
    want_rat = int(words["sync_ratio_fnv"], 16)

    code = code_path.read_bytes()
    div_off = SYNC_DIV_ADDR - ARM_CODE_BASE
    rat_off = SYNC_RATIO_ADDR - ARM_CODE_BASE
    if rat_off + 17 * 4 > len(code):
        return [f"bank0_CODE.bin too short ({len(code)} bytes) for sync tables"]

    got_div = fnv1a64(code[div_off : div_off + 128 * 4])
    got_rat = fnv1a64(code[rat_off : rat_off + 17 * 4])
    if got_div != want_div:
        errors.append(f"ARM sync DIVISION fnv 0x{got_div:016X} != 0x{want_div:016X}")
    if got_rat != want_rat:
        errors.append(f"ARM sync RATIO fnv 0x{got_rat:016X} != 0x{want_rat:016X}")
    return errors


def _pack_sharc_imm16_hl(word: int) -> bytes:
    return struct.pack("<HH", (word >> 16) & 0xFFFF, word & 0xFFFF)


def check_fx_core1_constants(core1_path: Path, csv_path: Path = FX_VERIFIED_CSV) -> list[str]:
    errors: list[str] = []
    words = load_verified_words(csv_path)
    clip_word = int(words["master_clip"], 16)
    sram = core1_path.read_bytes()

    clip_pat = _pack_sharc_imm16_hl(clip_word)
    if sram[MASTER_CLIP_OFFSET : MASTER_CLIP_OFFSET + 4] != clip_pat:
        errors.append(f"core1_sram master_clip immediate missing at 0x{MASTER_CLIP_OFFSET:X}")

    smooth_pat = _pack_sharc_imm16_hl(MASTER_SMOOTH_WORD)
    if sram[MASTER_SMOOTH_OFFSET : MASTER_SMOOTH_OFFSET + 4] != smooth_pat:
        errors.append(f"core1_sram master_smooth immediate missing at 0x{MASTER_SMOOTH_OFFSET:X}")

    cc7_count = sram.count(struct.pack("<I", CC7_SMOOTH_WORD))
    if cc7_count == 0:
        errors.append("core1_sram cc7_smooth DM word not found")
    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--code",
        type=Path,
        default=ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin",
        help="Path to unpacked v1.66 bank0_CODE.bin",
    )
    ap.add_argument(
        "--core1-sram",
        type=Path,
        default=ROOT / ".reference" / "lle166" / "FX" / "core1_sram.bin",
        help="Path to FX core1_sram.bin",
    )
    args = ap.parse_args(argv)

    errors: list[str] = []
    checks: list[tuple[str, list[str]]] = [
        ("fx-delay-time.csv", check_delay_time_csv()),
        ("fx-compressor-row.csv", check_compressor_row_csv()),
        ("master.rs FIRMWARE_CLIP", check_master_clip_constant()),
    ]
    if args.code.is_file():
        checks.append(("bank0_CODE.bin sync tables", check_arm_sync_tables(args.code)))
    else:
        print(f"SKIP bank0_CODE.bin (not found: {args.code})")
    if args.core1_sram.is_file():
        checks.append(
            ("core1_sram.bin master constants", check_fx_core1_constants(args.core1_sram))
        )
    else:
        print(f"SKIP core1_sram.bin (not found: {args.core1_sram})")

    for name, errs in checks:
        if errs:
            print(f"FAIL {name}:")
            for e in errs:
                print(f"  - {e}")
            errors.extend(errs)
        else:
            print(f"PASS {name}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
