#!/usr/bin/env python3
"""Verify provenance tags in fw_mod2.rs, lle_io/event/mod.rs, and sinc/step_join.rs.

Parses constants, closed-form laws, and golden tables directly from the Rust
sources (no duplicated literals) and cross-checks them against the committed
research CSVs (`docs/research/data/`) and, when present, local OS v1.66 images
(`bank0_CODE.bin` and FX `core1_sram.bin`).

The `PanelEvent` ids and `FRAMES_PER_SY_INTERRUPT` stay `EMPIRICAL`: the checks here
only confirm that literals are present in the image or equal to the expected value.

Exit codes:
  0  all active checks passed (missing default firmware images are skipped cleanly)
  1  verification mismatch or missing explicitly passed CLI path
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

DEFAULT_FW_MOD2 = ROOT / "crates/nord-core/src/fx/fw_mod2.rs"
DEFAULT_EVENT_MOD = ROOT / "crates/nord-core/src/lle_io/event/mod.rs"
DEFAULT_MIDI_RS = ROOT / "crates/nord-core/src/midi.rs"
DEFAULT_STEP_JOIN = ROOT / "crates/nord-core/src/sinc/step_join.rs"
DEFAULT_PITCH_LAW = ROOT / "crates/nord-core/src/sinc/pitch_law.rs"
DEFAULT_ARM_EVENTS = ROOT / "tools/arm_events.py"

DEFAULT_DENSE_CSV = ROOT / "docs/research/data/fx-mod2-dense.csv"
DEFAULT_JOINT_CSV = ROOT / "docs/research/data/fx-mod2-joint.csv"
DEFAULT_ROWS_CSV = ROOT / "docs/research/data/fx-mod2-rows.csv"

DEFAULT_BANK0_CODE = ROOT / "target/fw_unpacked/bank0_CODE.bin"
DEFAULT_CORE1_SRAM = ROOT / ".reference/lle166/FX/core1_sram.bin"

# Known OS v1.66 FX context bases (`docs/research/fx-mod2-types.md` s4).
CHOR4_I1 = 0xC13A4
CHOR5_I1 = 0xC14B8
MIDI_CC_DISPATCH_START = 0x85780
MIDI_CC_DISPATCH_LEN = 0x120


def _clean_num(raw: str) -> float:
    return float(raw.replace("_", "").strip())


def _clean_int(raw: str) -> int:
    return int(raw.replace("_", "").strip(), 0)


def _u32_to_f32(u: int) -> float:
    return struct.unpack("<f", struct.pack("<I", u & 0xFFFF_FFFF))[0]


def _require_pattern(pattern: str, text: str, label: str, flags: int = 0) -> re.Match[str]:
    m = re.search(pattern, text, flags)
    if not m:
        raise ValueError(f"Could not parse {label}")
    return m


def parse_fw_mod2(text: str) -> dict[str, object]:
    """Parse constants and closed-form coefficients directly from `fx/fw_mod2.rs`."""
    k_word = _clean_int(
        _require_pattern(r"const K:\s*u32\s*=\s*(0x[0-9A-Fa-f_]+);", text, "K").group(1)
    )
    poly_m = _require_pattern(
        r"const POLY:\s*\[u32;\s*3\]\s*=\s*\[([^\]]+)\];",
        text,
        "POLY",
    )
    poly = [_clean_int(x) for x in poly_m.group(1).split(",") if x.strip()]
    mix_slope = _clean_num(
        _require_pattern(r"const MIX_SLOPE:\s*f32\s*=\s*([0-9._eE+-]+);", text, "MIX_SLOPE").group(
            1
        )
    )
    mix_max_bits = _clean_int(
        _require_pattern(
            r"const MIX_MAX:\s*f32\s*=\s*f32::from_bits\((0x[0-9A-Fa-f_]+)\);",
            text,
            "MIX_MAX",
        ).group(1)
    )

    rate4_m = _require_pattern(
        r"scaled\(f64::from\(([0-9_]+)\s*\+\s*([0-9_]+)\s*\*\s*rate\)\)",
        text,
        "CHOR4 rate law",
    )
    ramp_m = _require_pattern(
        r"let ramp = \(\(vf - ([0-9._]+)\) / ([0-9._]+)\)\.clamp\(0\.0, 1\.0\);",
        text,
        "CHOR4 ramp knee",
    )
    d1e_m = _require_pattern(
        r"set_value\(-0x1E,\s*delays\.of\(([0-9._]+)\s*\+\s*([0-9._]+)\s*\*\s*ramp\)\);",
        text,
        "CHOR4 c[-0x1E] law",
    )
    d1d_m = _require_pattern(
        r"set_value\(-0x1D,\s*delays\.of\(([0-9._]+)\s*\+\s*([0-9._]+)\s*\*\s*ramp\)\);",
        text,
        "CHOR4 c[-0x1D] law",
    )
    dry_m = _require_pattern(
        r"set_value\(1,\s*([0-9._]+)\s*-\s*([0-9._]+)\s*\*\s*vf\);",
        text,
        "CHOR4 c[1] dry law",
    )

    rate5_m = _require_pattern(
        r"scaled\(([0-9._]+)\s*-\s*([0-9._]+)\s*\*\s*r\s*\+\s*([0-9._]+)\s*\*\s*r\s*\*\s*r\)",
        text,
        "CHOR5 rate law",
    )
    pole5_m = _require_pattern(
        r"let \(hi, lo\) = \(f32::from_bits\((0x[0-9A-Fa-f_]+)\),"
        r"\s*f32::from_bits\((0x[0-9A-Fa-f_]+)\)\);",
        text,
        "CHOR5 LFO pole",
    )
    j1c_m = _require_pattern(
        r"set_value\(\s*-0x1C,\s*delays\s*\.of\(([0-9._]+)\s*-\s*([0-9._]+)\s*\*\s*vf\s*\+\s*([0-9._]+)\s*\*\s*rf\s*\+\s*([0-9._]+)\s*\*\s*vf\s*\*\s*rf\)",
        text,
        "CHOR5 c[-0x1C] joint law",
        re.S,
    )
    j1b_m = _require_pattern(
        r"set_value\(\s*-0x1B,\s*delays\.of\(([0-9._]+)\s*\+\s*([0-9._]+)\s*\*\s*vf\s*-\s*([0-9._]+)\s*\*\s*rf\s*-\s*([0-9._]+)\s*\*\s*vf\s*\*\s*rf\)",
        text,
        "CHOR5 c[-0x1B] joint law",
        re.S,
    )

    return {
        "K": k_word,
        "POLY": poly,
        "MIX_SLOPE": mix_slope,
        "MIX_MAX": _u32_to_f32(mix_max_bits),
        "MIX_MAX_BITS": mix_max_bits,
        "rate4": (_clean_int(rate4_m.group(1)), _clean_int(rate4_m.group(2))),
        "ramp": (_clean_num(ramp_m.group(1)), _clean_num(ramp_m.group(2))),
        "d1e": (_clean_num(d1e_m.group(1)), _clean_num(d1e_m.group(2))),
        "d1d": (_clean_num(d1d_m.group(1)), _clean_num(d1d_m.group(2))),
        "dry": (_clean_num(dry_m.group(1)), _clean_num(dry_m.group(2))),
        "rate5": tuple(_clean_num(rate5_m.group(i)) for i in (1, 2, 3)),
        "pole5": (
            _u32_to_f32(_clean_int(pole5_m.group(1))),
            _u32_to_f32(_clean_int(pole5_m.group(2))),
        ),
        "j1c": tuple(_clean_num(j1c_m.group(i)) for i in (1, 2, 3, 4)),
        "j1b": tuple(_clean_num(j1b_m.group(i)) for i in (1, 2, 3, 4)),
    }


def verify_fw_mod2(
    rs_path: Path,
    dense_csv: Path,
    joint_csv: Path,
    rows_csv: Path,
    core1_sram: Path | None,
) -> list[str]:
    """Verify `fx/fw_mod2.rs` against dense/joint/rows CSVs and optional `core1_sram.bin`."""
    errors: list[str] = []
    parsed = parse_fw_mod2(rs_path.read_text(encoding="utf-8"))

    by_key: dict[tuple[int, str, str], list[tuple[int, int]]] = {}
    with dense_csv.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            ty = int(row["type"])
            if ty in (4, 5):
                by_key.setdefault((ty, row["id"], row["dm_word"]), []).append(
                    (int(row["value"]), int(row["word"], 16))
                )

    r4_off, r4_slope = parsed["rate4"]  # type: ignore[misc]
    max_r4 = max(abs((r4_off + r4_slope * v) - w) for v, w in by_key[(4, "Rate", "0xc1384")])
    if max_r4 != 0:
        errors.append(f"CHOR4 rate c[-0x20] max int error = {max_r4} (expected 0)")

    mix_slope = float(parsed["MIX_SLOPE"])  # type: ignore[arg-type]
    mix_max = float(parsed["MIX_MAX"])  # type: ignore[arg-type]
    knee, div = parsed["ramp"]  # type: ignore[misc]
    d1e_a, d1e_b = parsed["d1e"]  # type: ignore[misc]
    d1d_a, d1d_b = parsed["d1d"]  # type: ignore[misc]
    dry_a, dry_b = parsed["dry"]  # type: ignore[misc]

    amt_checks = [
        ("0xc13a1", "c[-3]", lambda v: min(v * mix_slope, mix_max), 1.0e-7),
        (
            "0xc13a2",
            "c[-2]",
            lambda v: max(0.0, min((v - mix_max / mix_slope) * mix_slope, mix_max)),
            1.0e-7,
        ),
        ("0xc13a5", "c[1]", lambda v: dry_a - dry_b * v, 1.0e-7),
        (
            "0xc1386",
            "c[-0x1E]",
            lambda v: d1e_a + d1e_b * max(0.0, min((v - knee) / div, 1.0)),
            1.0e-5,
        ),
        (
            "0xc1387",
            "c[-0x1D]",
            lambda v: d1d_a + d1d_b * max(0.0, min((v - knee) / div, 1.0)),
            1.0e-5,
        ),
    ]
    for dm, label, fn, tol in amt_checks:
        pts = by_key[(4, "Amt", dm)]
        if len(pts) != 44:
            errors.append(f"CHOR4 {label} ({dm}): expected 44 dense points, got {len(pts)}")
        err = max(abs(fn(v) - _u32_to_f32(w)) for v, w in pts)
        if err > tol:
            errors.append(f"CHOR4 {label} ({dm}) max abs err {err:.3e} > {tol:.1e}")

    c0, c1, c2 = parsed["rate5"]  # type: ignore[misc]
    r5_err = max(
        abs(round(c0 - c1 * v + c2 * v * v) - w) / max(w, 1)
        for v, w in by_key[(5, "Rate", "0xc149b")]
    )
    if r5_err > 5.0e-5:
        errors.append(f"CHOR5 rate c[-0x1D] max rel err {r5_err:.3e} > 5e-5")

    hi, lo = parsed["pole5"]  # type: ignore[misc]
    p5_err = max(
        abs((hi + (lo - hi) * v / 127.0) - _u32_to_f32(w))
        for v, w in by_key[(5, "Rate", "0xc149a")]
    )
    if p5_err > 1.0e-7:
        errors.append(f"CHOR5 LFO pole c[-0x1E] max abs err {p5_err:.3e} > 1e-7")

    joint_by_dm: dict[str, list[tuple[int, int, int]]] = {}
    with joint_csv.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            if int(row["type"]) == 5:
                joint_by_dm.setdefault(row["dm_word"], []).append(
                    (int(row["rate"]), int(row["amount"]), int(row["word"], 16))
                )

    a0, a1, a2, a3 = parsed["j1c"]  # type: ignore[misc]
    b0, b1, b2, b3 = parsed["j1b"]  # type: ignore[misc]
    for dm, label, fn, tol in [
        ("0xc149c", "c[-0x1C]", lambda r, a: a0 - a1 * a + a2 * r + a3 * a * r, 1.5e-5),
        ("0xc149d", "c[-0x1B]", lambda r, a: b0 + b1 * a - b2 * r - b3 * a * r, 1.5e-5),
    ]:
        pts = joint_by_dm[dm]
        if len(pts) != 132:
            errors.append(f"CHOR5 joint {label} ({dm}): expected 132 points, got {len(pts)}")
        err = max(abs(fn(r, a) - _u32_to_f32(w)) for r, a, w in pts)
        if err > tol:
            errors.append(f"CHOR5 joint {label} ({dm}) max abs err {err:.3e} > {tol:.1e}")

    k_word = int(parsed["K"])  # type: ignore[arg-type]
    with rows_csv.open(encoding="utf-8", newline="") as f:
        phas0_25 = next(
            (
                int(r["word"], 16)
                for r in csv.DictReader(f)
                if r["name"] == "phas0" and r["offset"] == "25"
            ),
            None,
        )
    if phas0_25 != k_word:
        errors.append(f"K mismatch vs fx-mod2-rows.csv phas0,25: 0x{k_word:08X} != {phas0_25}")

    if core1_sram is not None:
        raw = core1_sram.read_bytes()

        def rd32(addr: int) -> int:
            return struct.unpack_from("<I", raw, addr * 4)[0]

        poly = list(parsed["POLY"])  # type: ignore[arg-type]
        for idx, want in enumerate(poly):
            got = rd32(CHOR4_I1 + 0xC + idx)
            if got != want:
                errors.append(
                    f"core1_sram CHOR4 c[{0xC + idx:#x}] mismatch: fw=0x{got:08X} rs=0x{want:08X}"
                )
        got_k4 = rd32(CHOR4_I1 + 0x14)
        got_k5 = rd32(CHOR5_I1 + 6)
        if got_k4 != k_word:
            errors.append(
                f"core1_sram CHOR4 c[0x14] K mismatch: fw=0x{got_k4:08X} rs=0x{k_word:08X}"
            )
        if got_k5 != k_word:
            errors.append(f"core1_sram CHOR5 c[6] K mismatch: fw=0x{got_k5:08X} rs=0x{k_word:08X}")

    return errors


def parse_midi_pedal_ccs(midi_text: str) -> dict[str, int]:
    """Parse pedal CC constants directly from `crates/nord-core/src/midi.rs`."""
    out: dict[str, int] = {}
    for name in ("SUSTAIN_PEDAL", "SOSTENUTO_PEDAL", "SOFT_PEDAL", "CONTROL_PEDAL"):
        m = _require_pattern(rf"pub const {name}:\s*u8\s*=\s*([0-9_]+);", midi_text, name)
        out[name] = _clean_int(m.group(1))
    return out


def parse_arm_events(arm_events_text: str) -> dict[str, object]:
    """Parse verified event tags and encoder map from `tools/arm_events.py`."""
    tag_enc = _clean_int(
        _require_pattern(
            r"TAG_ENCODER\s*=\s*(0x[0-9A-Fa-f_]+)", arm_events_text, "TAG_ENCODER"
        ).group(1)
    )
    tag_key = _clean_int(
        _require_pattern(r"TAG_KEY\s*=\s*(0x[0-9A-Fa-f_]+)", arm_events_text, "TAG_KEY").group(1)
    )
    q_tab = _clean_int(
        _require_pattern(
            r"QUEUE_TABLE\s*=\s*(0x[0-9A-Fa-f_]+)", arm_events_text, "QUEUE_TABLE"
        ).group(1)
    )
    enc_m = _require_pattern(
        r"ENCODER_PAIR_OF_ID:\s*dict\[int,\s*int\]\s*=\s*\{([^}]+)\}",
        arm_events_text,
        "ENCODER_PAIR_OF_ID",
    )
    enc_ids = [int(k.split(":")[0].strip()) for k in enc_m.group(1).split(",") if ":" in k]
    return {
        "TAG_ENCODER": tag_enc,
        "TAG_KEY": tag_key,
        "QUEUE_TABLE": q_tab,
        "ENCODER_IDS": enc_ids,
    }


def _arm_cmp_r2_imms(code: bytes, start: int, length: int) -> set[int]:
    imms: set[int] = set()
    chunk = code[start : start + length]
    for i in range(0, len(chunk) - 3, 4):
        w = struct.unpack_from("<I", chunk, i)[0]
        if (w & 0x0FF0_0F00) == 0x0350_0000 and ((w >> 16) & 0xF) == 2:
            imm = w & 0xFF
            rot = ((w >> 8) & 0xF) * 2
            val = ((imm >> rot) | (imm << (32 - rot))) & 0xFFFF_FFFF if rot else imm
            imms.add(val)
    return imms


def verify_event_mod(
    event_rs: Path,
    midi_rs: Path,
    arm_events_py: Path,
    bank0_code: Path | None,
) -> list[str]:
    """Verify `lle_io/event/mod.rs` vs `midi.rs`, `arm_events.py`, and optional `bank0_CODE.bin`."""
    errors: list[str] = []
    event_text = event_rs.read_text(encoding="utf-8")
    ccs = parse_midi_pedal_ccs(midi_rs.read_text(encoding="utf-8"))
    arm_ev = parse_arm_events(arm_events_py.read_text(encoding="utf-8"))

    for sym in ("SUSTAIN_PEDAL", "SOSTENUTO_PEDAL", "SOFT_PEDAL", "CONTROL_PEDAL"):
        if f"cc::{sym}" not in event_text:
            errors.append(f"event/mod.rs missing Pedal::from_cc reference to cc::{sym}")

    for enc_id in arm_ev["ENCODER_IDS"]:  # type: ignore[union-attr]
        if not re.search(rf"\b{enc_id}\b", event_text):
            errors.append(f"event/mod.rs doc missing encoder id {enc_id} from arm_events.py")

    if bank0_code is not None:
        code = bank0_code.read_bytes()
        cmps = _arm_cmp_r2_imms(code, MIDI_CC_DISPATCH_START, MIDI_CC_DISPATCH_LEN)
        for name in ("SUSTAIN_PEDAL", "SOSTENUTO_PEDAL", "SOFT_PEDAL"):
            cc_val = ccs[name]
            if cc_val not in cmps:
                errors.append(
                    f"bank0_CODE.bin dispatch at 0x{0xC0000000 + MIDI_CC_DISPATCH_START:08X} "
                    f"missing cmp r2, #{cc_val} ({name})"
                )
        for label in ("TAG_ENCODER", "TAG_KEY", "QUEUE_TABLE"):
            val = int(arm_ev[label])  # type: ignore[arg-type]
            if struct.pack("<I", val) not in code:
                errors.append(f"bank0_CODE.bin missing {label} literal 0x{val:08X}")

    return errors


def parse_step_join(text: str) -> dict[str, object]:
    """Parse `FRAMES_PER_SY_INTERRUPT`, `ORACLE`, and measured entries from `sinc/step_join.rs`."""
    frames = _clean_num(
        _require_pattern(
            r"pub const FRAMES_PER_SY_INTERRUPT:\s*f64\s*=\s*([0-9._]+);",
            text,
            "FRAMES_PER_SY_INTERRUPT",
        ).group(1)
    )
    oracle_m = _require_pattern(
        r"const ORACLE:\s*\[[^\n]+\]\s*=\s*\[(.*?)\];",
        text,
        "ORACLE",
        re.S,
    )
    oracle: list[tuple[int, int, float, int]] = []
    for row_m in re.finditer(
        r"\(\s*([0-9_]+)\s*,\s*([0-9_]+)\s*,\s*([0-9._]+)\s*,\s*(0x[0-9A-Fa-f_]+)\s*\)",
        oracle_m.group(1),
    ):
        oracle.append(
            (
                _clean_int(row_m.group(1)),
                _clean_int(row_m.group(2)),
                _clean_num(row_m.group(3)),
                _clean_int(row_m.group(4)),
            )
        )
    if not oracle:
        raise ValueError("ORACLE table in step_join.rs parsed empty")

    unpack_m = _require_pattern(
        r"fn unpack_matches_the_six_measured_entries\(\)\s*\{.*?for \(e, ratio\) in \[(.*?)\]",
        text,
        "unpack_matches_the_six_measured_entries",
        re.S,
    )
    measured: list[tuple[int, float]] = []
    for m in re.finditer(r"\(\s*(0x[0-9A-Fa-f_]+)\s*,\s*([0-9._]+)\s*\)", unpack_m.group(1)):
        measured.append((_clean_int(m.group(1)), _clean_num(m.group(2))))

    return {
        "FRAMES_PER_SY_INTERRUPT": frames,
        "ORACLE": oracle,
        "MEASURED": measured,
    }


def _unpack_ratio(e: int) -> float:
    exp = e >> 11
    man = (e & 0x7FF) / 2048.0
    if exp == 0:
        return 0.625 * man
    return 0.625 * (2.0 ** (exp - 1)) * (1.0 + man)


def verify_step_join(step_join_rs: Path, pitch_law_rs: Path) -> list[str]:
    """Verify `sinc/step_join.rs` against `pitch_law.rs` SY frame rate and ORACLE semitone law."""
    errors: list[str] = []
    sj = parse_step_join(step_join_rs.read_text(encoding="utf-8"))
    pl_text = pitch_law_rs.read_text(encoding="utf-8")
    sy_rate = _clean_num(
        _require_pattern(
            r"pub const SY_FRAME_RATE_HZ:\s*f64\s*=\s*([0-9._]+);",
            pl_text,
            "SY_FRAME_RATE_HZ",
        ).group(1)
    )

    if sj["FRAMES_PER_SY_INTERRUPT"] != 2.0:
        errors.append(f"FRAMES_PER_SY_INTERRUPT = {sj['FRAMES_PER_SY_INTERRUPT']} (expected 2.0)")

    for e, ratio in sj["MEASURED"]:  # type: ignore[union-attr]
        got = _unpack_ratio(e)
        if abs(got - ratio) >= 1.0e-12:
            errors.append(f"unpack_ratio(0x{e:04X}) = {got} != {ratio}")

    for key, root, rate, word in sj["ORACLE"]:  # type: ignore[union-attr]
        native = rate / sy_rate * math.pow(2.0, (key - root) / 12.0)
        step = word / 16_777_216.0
        rel_err = abs(step / native - 1.0)
        if rel_err >= 5.0e-3:
            errors.append(f"ORACLE key {key} rel err {rel_err:.4e} >= 5e-3")

    return errors


def _resolve_optional(
    explicit: str | None, default: Path, label: str
) -> tuple[Path | None, str | None]:
    if explicit is not None:
        p = Path(explicit)
        if not p.is_file():
            return None, f"ERROR: explicit --{label} path does not exist: {p}"
        return p, None
    if default.is_file():
        return default, None
    return None, None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--fw-mod2", default=str(DEFAULT_FW_MOD2))
    ap.add_argument("--event-mod", default=str(DEFAULT_EVENT_MOD))
    ap.add_argument("--midi-rs", default=str(DEFAULT_MIDI_RS))
    ap.add_argument("--step-join", default=str(DEFAULT_STEP_JOIN))
    ap.add_argument("--pitch-law", default=str(DEFAULT_PITCH_LAW))
    ap.add_argument("--arm-events", default=str(DEFAULT_ARM_EVENTS))
    ap.add_argument("--dense-csv", default=str(DEFAULT_DENSE_CSV))
    ap.add_argument("--joint-csv", default=str(DEFAULT_JOINT_CSV))
    ap.add_argument("--rows-csv", default=str(DEFAULT_ROWS_CSV))
    ap.add_argument("--bank0-code", default=None)
    ap.add_argument("--core1-sram", default=None)
    args = ap.parse_args(argv)

    bank0_code, err = _resolve_optional(args.bank0_code, DEFAULT_BANK0_CODE, "bank0-code")
    if err:
        print(err, file=sys.stderr)
        return 1
    core1_sram, err = _resolve_optional(args.core1_sram, DEFAULT_CORE1_SRAM, "core1-sram")
    if err:
        print(err, file=sys.stderr)
        return 1

    if bank0_code is None:
        print(f"SKIP: optional bank0_CODE.bin not found at {DEFAULT_BANK0_CODE}")
    if core1_sram is None:
        print(f"SKIP: optional core1_sram.bin not found at {DEFAULT_CORE1_SRAM}")

    errors: list[str] = []
    errors.extend(
        verify_fw_mod2(
            Path(args.fw_mod2),
            Path(args.dense_csv),
            Path(args.joint_csv),
            Path(args.rows_csv),
            core1_sram,
        )
    )
    errors.extend(
        verify_event_mod(
            Path(args.event_mod),
            Path(args.midi_rs),
            Path(args.arm_events),
            bank0_code,
        )
    )
    errors.extend(verify_step_join(Path(args.step_join), Path(args.pitch_law)))

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    print(
        "OK: fw_mod2.rs (dense+joint+rows"
        + ("+core1_sram" if core1_sram else "")
        + "), lle_io/event/mod.rs (midi+arm_events"
        + ("+bank0_CODE" if bank0_code else "")
        + "), sinc/step_join.rs (pitch_law+ORACLE)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
