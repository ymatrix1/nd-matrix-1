#!/usr/bin/env python3
"""Compare `crates/nord-core/src/fx/mod1_dynamic.rs` constants against firmware CSV tables.

Reads only git-tracked research CSVs (`docs/research/data/fx-mod1-rows.csv`,
`docs/research/data/fx-mod1-dense.csv`) and the Rust source file — zero firmware bytes or
disassembly (D20/D128). Every `AWAH_*` and `PUMP_ATTACK_S` constant in `mod1_dynamic.rs` is a
legacy fallback model (used after a panel edit or with the Mod 1 port off); this script reports
the exact measured difference against the firmware `awah` (types 6, 7) and `pump` (types 10, 11)
record words and confirms why none of them should be promoted to `VERIFIED` unchanged.

Usage:
    uv run python tools/verify_mod1_dynamic.py
"""

from __future__ import annotations

import csv
import math
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST_FILE = ROOT / "crates/nord-core/src/fx/mod1_dynamic.rs"
ROWS_CSV = ROOT / "docs/research/data/fx-mod1-rows.csv"
DENSE_CSV = ROOT / "docs/research/data/fx-mod1-dense.csv"

AUDIO_FS_HZ = 48_000.0
# In `fx-mod1-rows.csv`, `awah` c[4] = 1 (one block of 2 frames per call) => 24 kHz call rate.
FW_CALL_FS_HZ = 24_000.0

CONST_RE = re.compile(r"^const\s+(AWAH_[A-Z0-9_]+|PUMP_[A-Z0-9_]+)\s*:\s*f32\s*=\s*([^;]+);", re.M)


def hex_to_f32(word: str) -> float:
    """Decode a 32-bit hex word (e.g. `0x3f7d70a4`) as IEEE-754 single-precision float."""
    return struct.unpack("<f", struct.pack("<I", int(word, 16)))[0]


def pole_tau_ms(coeff: float, fs_hz: float) -> float:
    """Continuous-time time constant (ms) of a one-pole smoother `y += (1 - coeff) * (x - y)`."""
    return -1_000.0 / (fs_hz * math.log(coeff))


def load_rust_constants(path: Path = RUST_FILE) -> dict[str, str]:
    """Extract raw `const AWAH_*` / `const PUMP_*` initializers from `mod1_dynamic.rs`."""
    text = path.read_text(encoding="utf-8")
    return {m.group(1): m.group(2).strip() for m in CONST_RE.finditer(text)}


def load_row_words(name: str, path: Path = ROWS_CSV) -> dict[int, float]:
    """Load `{offset: f32_value}` for a module row from `fx-mod1-rows.csv`."""
    out: dict[int, float] = {}
    with path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            if row["name"] == name:
                out[int(row["offset"])] = hex_to_f32(row["word"])
    return out


def load_dense_type_words(
    fx_type: str, param_id: str, path: Path = DENSE_CSV
) -> dict[str, list[tuple[int, float]]]:
    """Load `{dm_word: [(value, f32_word), ...]}` for one Mod 1 type and parameter."""
    out: dict[str, list[tuple[int, float]]] = {}
    with path.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            if row["type"] == fx_type and row["id"] == param_id:
                out.setdefault(row["dm_word"], []).append(
                    (int(row["value"]), hex_to_f32(row["word"]))
                )
    return out


@dataclass(frozen=True)
class Comparison:
    name: str
    rust_value: float
    fw_value: float
    unit: str
    note: str

    @property
    def rel_error_pct(self) -> float:
        return 100.0 * (self.rust_value - self.fw_value) / self.fw_value if self.fw_value else 0.0


def build_comparisons(
    consts: dict[str, str] | None = None,
    rows_path: Path = ROWS_CSV,
    dense_path: Path = DENSE_CSV,
) -> list[Comparison]:
    """Build measured comparisons between `mod1_dynamic.rs` and firmware CSV tables."""
    c = consts if consts is not None else load_rust_constants()
    pump_row = load_row_words("pump", rows_path)
    t6 = load_dense_type_words("6", "Rate", dense_path)
    t7 = load_dense_type_words("7", "Rate", dense_path)

    # Unit 3 A-WAH record offsets (base c[0] = 0xc1946 in fx-mod1-dense.csv):
    # c[-22] = 0xc1930 (slow/release coeff), c[-21] = 0xc1931 (fast/attack coeff),
    # c[-20] = 0xc1932 (rate/sens table), c[-13.. -11] = 0xc1939..0xc193b,
    # c[-8.. -6] = 0xc193e..0xc1940.
    t6_rel_ms = pole_tau_ms(t6["0xc1930"][0][1], FW_CALL_FS_HZ)
    t6_att_ms = pole_tau_ms(t6["0xc1931"][0][1], FW_CALL_FS_HZ)
    t7_rel_ms = pole_tau_ms(t7["0xc1930"][0][1], FW_CALL_FS_HZ)
    t7_att_ms = pole_tau_ms(t7["0xc1931"][0][1], FW_CALL_FS_HZ)

    t6_fc_min = t6["0xc193f"][0][1] * AUDIO_FS_HZ / math.pi
    t6_fc_max = (t6["0xc193f"][0][1] + t6["0xc193a"][0][1]) * AUDIO_FS_HZ / math.pi
    t7_fc_min = t7["0xc193f"][0][1] * AUDIO_FS_HZ / math.pi
    t7_fc_max = (t7["0xc193f"][0][1] + t7["0xc193a"][0][1]) * AUDIO_FS_HZ / math.pi

    t6_damp_max = 2.0 * (t6["0xc193e"][0][1] + t6["0xc1939"][0][1])
    t7_damp = 2.0 * (t7["0xc193e"][0][1] + t7["0xc1939"][0][1])

    pump_tau_ms = pole_tau_ms(pump_row[-9], FW_CALL_FS_HZ)

    t6_rate_vals = [v for _, v in sorted(t6["0xc1932"])]
    t6_rate_span = t6_rate_vals[-1] / t6_rate_vals[0]

    return [
        Comparison(
            "AWAH_ATTACK_S (vs type 6 c[-21])",
            float(c["AWAH_ATTACK_S"]) * 1_000.0,
            t6_att_ms,
            "ms",
            "EMPIRICAL: single 5 ms attack vs energy-squared follower",
        ),
        Comparison(
            "AWAH_ATTACK_S (vs type 7 c[-21])",
            float(c["AWAH_ATTACK_S"]) * 1_000.0,
            t7_att_ms,
            "ms",
            "EMPIRICAL: single 5 ms attack vs energy-squared follower",
        ),
        Comparison(
            "AWAH_RELEASE_S (vs type 6 c[-22])",
            float(c["AWAH_RELEASE_S"]) * 1_000.0,
            t6_rel_ms,
            "ms",
            "ASSUMED: single 120 ms release vs firmware per-type coeff",
        ),
        Comparison(
            "AWAH_RELEASE_S (vs type 7 c[-22])",
            float(c["AWAH_RELEASE_S"]) * 1_000.0,
            t7_rel_ms,
            "ms",
            "ASSUMED: single 120 ms release vs firmware per-type coeff",
        ),
        Comparison(
            "AWAH_SENS_SPAN (10^2 vs c[-20])",
            10.0 ** float(c["AWAH_SENS_SPAN_DECADES"]),
            t6_rate_span,
            "x",
            "ASSUMED: 2-decade exponential vs firmware c[-20] span",
        ),
        Comparison(
            "AWAH_A_FC_MIN_HZ (vs type 6)",
            float(c["AWAH_A_FC_MIN_HZ"]),
            t6_fc_min,
            "Hz",
            "ASSUMED: 2*r13*fs/(2*pi) linear SVF approximation",
        ),
        Comparison(
            "AWAH_A_FC_MAX_HZ (vs type 6)",
            float(c["AWAH_A_FC_MIN_HZ"]) * float(c["AWAH_A_SPAN"]),
            t6_fc_max,
            "Hz",
            "ASSUMED: span 8.0x vs firmware 7.25x",
        ),
        Comparison(
            "AWAH_A_DAMP (vs type 6 max 2*r12)",
            float(c["AWAH_A_DAMP"]),
            t6_damp_max,
            "",
            "ASSUMED: fixed damp vs firmware swept 0.10..0.44",
        ),
        Comparison(
            "AWAH_B_FC_MIN_HZ (vs type 7)",
            float(c["AWAH_B_FC_MIN_HZ"]),
            t7_fc_min,
            "Hz",
            "ASSUMED: model B differs widely from firmware type 7",
        ),
        Comparison(
            "AWAH_B_FC_MAX_HZ (vs type 7)",
            float(c["AWAH_B_FC_MIN_HZ"]) * float(c["AWAH_B_SPAN"]),
            t7_fc_max,
            "Hz",
            "ASSUMED: span 24.0x vs firmware 65.4x",
        ),
        Comparison(
            "AWAH_B_DAMP (vs type 7 2*r12)",
            float(c["AWAH_B_DAMP"]),
            t7_damp,
            "",
            "ASSUMED: fixed 0.20 vs firmware fixed 0.2384",
        ),
        Comparison(
            "PUMP_ATTACK_S (vs c[-9] tau)",
            float(c["PUMP_ATTACK_S"]) * 1_000.0,
            pump_tau_ms,
            "ms",
            "ASSUMED: linear ramp vs clipped parabola + 1-pole smoother",
        ),
    ]


def main() -> int:
    consts = load_rust_constants()
    if consts.get("PUMP_PED_ON") != "64.0 / 127.0" or consts.get("PUMP_PED_OFF") != "PUMP_PED_ON":
        print(
            "FAIL: unexpected PUMP_PED thresholds: "
            f"{consts.get('PUMP_PED_ON')}, {consts.get('PUMP_PED_OFF')}"
        )
        return 1

    print("mod1_dynamic.rs vs firmware CSV comparison (24 kHz FX call rate, 48 kHz SVF):")
    print(f"{'Constant':<36} {'Rust':>10} {'FW':>10} {'Err %':>8}  Note")
    for item in build_comparisons(consts):
        unit = item.unit
        print(
            f"{item.name:<36} {item.rust_value:>8.2f}{unit:<2} {item.fw_value:>8.2f}{unit:<2} "
            f"{item.rel_error_pct:>+7.1f}%  {item.note}"
        )
    print("\nPromoted to VERIFIED: 0 (PUMP_PED_ON/OFF already VERIFIED via tools/arm_pump_ped.py).")
    print(
        "render_opts_reverb.rs: 7 ASSUMED tags are project-defined CLI flag spellings "
        "(no hardware counterpart)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
