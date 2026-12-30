"""Verify FX table constants in ``crates/nord-core/src/fx/tables.rs``.

Checks against repo data and optional OS v1.66 ``bank0_CODE.bin``.
Zero firmware bytes or disassembly are stored here (D20/D128).
"""

from __future__ import annotations

import csv
import math
import os
import re
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FX_PARAM_FITS = ROOT / "docs" / "research" / "data" / "fx-param-fits.csv"
TABLES_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "tables.rs"
FW_DELAY_TABLE_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_table.rs"
FW_DELAY_SYNC_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_delay_sync.rs"
DEFAULT_BANK0 = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"

DSP_FRAME_RATE_HZ = 43402.34375


def u32_hex_to_f32(text: str) -> float:
    return struct.unpack("<f", struct.pack("<I", int(text, 16)))[0]


def parse_samples(samples: str) -> dict[int, float]:
    return {int(k): u32_hex_to_f32(v) for k, v in (pair.split(":") for pair in samples.split(";"))}


def bilinear_lowpass_hz(a: float, fs: float) -> float:
    return math.atan(a / (2.0 - a)) * fs / math.pi


def bilinear_highpass_hz(pole_neg: float, fs: float) -> float:
    p = -pole_neg
    return math.atan((1.0 - p) / (1.0 + p)) * fs / math.pi


def verify_eq_corners_and_gain(csv_path: Path = FX_PARAM_FITS) -> dict[str, object]:
    """Extract bass/treble bilinear corners and gain slopes from ``fx-param-fits.csv``."""
    bass_hz: dict[str, float] = {}
    treble_hz: dict[str, float] = {}
    cut_slopes: list[float] = []
    boost_slopes: list[float] = []

    with csv_path.open(newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["slot"] != "Amp" or row["type"] != "0":
                continue
            s = parse_samples(row["samples"])
            if row["id"] == "Edt_Effects_kAmpBass":
                if row["ctx"] in ("-2", "-20"):
                    fs = 2.0 * DSP_FRAME_RATE_HZ if row["kinds"] == "synth" else DSP_FRAME_RATE_HZ
                    bass_hz[f"{row['list']}#{row['entry']}:{row['kinds']}"] = bilinear_lowpass_hz(
                        s[0], fs
                    )
                elif row["list"] == "0xc04438d8" and row["ctx"] == "-32":
                    for cnt in (-60, -45, -30, -15):
                        cut_slopes.append(20.0 * math.log10(1.0 + s[cnt]) / cnt)
                    for cnt in (15, 30, 45, 60):
                        boost_slopes.append(20.0 * math.log10(1.0 + s[cnt]) / cnt)
            elif row["id"] == "Edt_Effects_kAmpTreble" and row["ctx"] in ("-10", "-28"):
                fs = 2.0 * DSP_FRAME_RATE_HZ if row["kinds"] == "synth" else DSP_FRAME_RATE_HZ
                treble_hz[f"{row['list']}#{row['entry']}:{row['kinds']}"] = bilinear_highpass_hz(
                    s[0], fs
                )

    return {
        "bass_hz": bass_hz,
        "treble_hz": treble_hz,
        "cut_db_per_count_max_err": max(abs(x - 0.25) for x in cut_slopes),
        "boost_db_per_count_mean": sum(boost_slopes) / len(boost_slopes),
        "boost_db_per_count_63_64_max_err": max(abs(x - 0.25 * 63.0 / 64.0) for x in boost_slopes),
    }


def parse_rust_array(path: Path, name: str, cast) -> list:
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"const\s+{name}\b[^=]*=\s*\[([^\]]+)\]", text)
    if not m:
        raise ValueError(f"Array {name} not found in {path}")
    return [cast(tok) for tok in re.findall(r"0x[0-9a-fA-F]+|-?\d+(?:\.\d+)?", m.group(1))]


def parse_rust_f32(path: Path, name: str) -> float:
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"const\s+{name}\s*:\s*f32\s*=\s*([0-9_.]+)\s*;", text)
    if not m:
        raise ValueError(f"Constant {name} not found in {path}")
    return float(m.group(1).replace("_", ""))


def eq_corner_mismatches(eq: dict[str, object], tables_rs: Path = TABLES_RS) -> list[str]:
    """Names of the ``tables.rs`` EQ corners that differ from the CSV corners by 0.01 Hz or more."""
    bad = []
    for name, key in (("EQ_BASS_HZ", "bass_hz"), ("EQ_TREBLE_HZ", "treble_hz")):
        want = parse_rust_f32(tables_rs, name)
        if not eq[key] or any(abs(hz - want) >= 0.01 for hz in eq[key].values()):
            bad.append(name)
    return bad


def fw_delay_index(table: list[int], v: int) -> float:
    if v >= 16256:
        return 20.0
    if v <= 0:
        return 1500.0
    i = len(table) - 1
    while i != 28 and v > table[i - 46]:
        i -= 46
    while v > table[i]:
        i -= 1
    if v == table[i]:
        return float(i)
    return float(i) + float(table[i] - v) / float(table[i] - table[i + 1])


def compare_delay_time_ms(
    tables_rs: Path = TABLES_RS,
    fw_table_rs: Path = FW_DELAY_TABLE_RS,
) -> dict[str, object]:
    """Compare ``DELAY_TIME_MS[i]`` against ``fw_delay_time::delay_index(i * 128)``."""
    dly_ms = parse_rust_array(tables_rs, "DELAY_TIME_MS", float)
    fw_tbl = parse_rust_array(fw_table_rs, "FW_DELAY_TABLE", int)
    max_abs = 0.0
    max_abs_i = 0
    max_rel = 0.0
    max_rel_i = 0
    gt_1pct: list[int] = []
    for i, val in enumerate(dly_ms):
        ref = fw_delay_index(fw_tbl, i * 128)
        err = abs(val - ref)
        rel = err / ref
        if err > max_abs:
            max_abs, max_abs_i = err, i
        if rel > max_rel:
            max_rel, max_rel_i = rel, i
        if rel > 0.01:
            gt_1pct.append(i)
    return {
        "max_abs_ms": max_abs,
        "max_abs_idx": max_abs_i,
        "max_rel": max_rel,
        "max_rel_idx": max_rel_i,
        "gt_1pct_indices": gt_1pct,
    }


def check_bank0_delay_tables(bank0_path: Path | None = None) -> dict[str, int] | None:
    """Locate ``FW_DELAY_TABLE``, ``DIVISION``, and ``RATIO_BITS`` in ``bank0_CODE.bin``."""
    path = bank0_path or Path(os.environ.get("NS4_BANK0_CODE", str(DEFAULT_BANK0)))
    if not path.is_file():
        return None
    data = path.read_bytes()
    fw_tbl = parse_rust_array(FW_DELAY_TABLE_RS, "FW_DELAY_TABLE", int)
    ratio_bits = parse_rust_array(FW_DELAY_SYNC_RS, "RATIO_BITS", lambda s: int(s, 16))
    division = parse_rust_array(FW_DELAY_SYNC_RS, "DIVISION", int)

    tbl_bytes = struct.pack(f"<{len(fw_tbl)}H", *fw_tbl)
    div_bytes = struct.pack(f"<{len(division)}I", *division)
    ratio_bytes = struct.pack(f"<{len(ratio_bits)}I", *ratio_bits)

    tbl_off = data.find(tbl_bytes)
    div_off = data.find(div_bytes)
    ratio_off = data.find(ratio_bytes)
    if tbl_off < 0 or div_off < 0 or ratio_off < 0:
        raise AssertionError(
            f"Table missing in {path}: tbl={tbl_off} div={div_off} ratio={ratio_off}"
        )
    return {"fw_delay_table": tbl_off, "division": div_off, "ratio_bits": ratio_off}


def main() -> None:
    eq = verify_eq_corners_and_gain()
    print("EQ bass Hz:", eq["bass_hz"])
    print("EQ treble Hz:", eq["treble_hz"])
    print(f"EQ cut dB/count max err vs 0.25: {eq['cut_db_per_count_max_err']:.2e}")
    print(
        f"EQ boost dB/count mean: {eq['boost_db_per_count_mean']:.6f} "
        f"(err vs 0.25*63/64: {eq['boost_db_per_count_63_64_max_err']:.2e})"
    )
    dly = compare_delay_time_ms()
    print("DELAY_TIME_MS vs fw_delay_index:", dly)
    offs = check_bank0_delay_tables()
    if offs is not None:
        print("bank0_CODE.bin offsets:", {k: hex(v) for k, v in offs.items()})
    else:
        print("bank0_CODE.bin not present; skipped binary offset check")
    bad = eq_corner_mismatches(eq)
    if bad:
        raise SystemExit(f"tables.rs corners differ from fx-param-fits.csv: {', '.join(bad)}")


if __name__ == "__main__":
    main()
