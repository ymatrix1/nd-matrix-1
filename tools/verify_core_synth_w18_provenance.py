#!/usr/bin/env python3
"""Verify Wave 18 provenance tags for `crates/nord-core/src/synth/`.

Covers the 7 Wave 18 target files, reading the checked constants from the Rust sources:
1. `synth/measured.rs`: parses `SUPERSAW_VOICES` and `SUPERSAW_OUTER_CENTS`, checks
   `SUPERSAW_VOICES` against the 5 SUPER types (`22..=26`, `a=0, b=0`) in
   `docs/research/data/synth-p-words.csv` (`P[-32..-17]` ratio count, equal weights
   `P[-16..-9] = 1/sqrt(2)`) and `p_stage_words::WORD_VOICES * 2`. The type range, the cent
   spacing, the spacing/symmetry bound and the weight error come from the doc comment of
   `SUPERSAW_VOICES`; the outer span and the difference to `SUPERSAW_OUTER_CENTS(10.0)` from the
   divergence note of `SUPERSAW_OUTER_CENTS` (D2026).
2. `synth/p_table.rs`: parses `SAW`, `PULSE`, `NOISE` rows and checks `P[16]` words and
   the `NOISE.gain == SAW.gain` and `PULSE` type 3 square ratios (reporting types 4/5).
3. `synth/p_words.rs`: parses `GAIN_PER_P16`, `ORACLE_SUPER_ROW`, and `ROWS`; verifies
   `engine_gain` against `synth-p-words.csv` and `ORACLE_SUPER_ROW` against
   `docs/research/data/synth-osc-gain-oracle.csv`.
4. `synth/fw_filter.rs`: parses `FW_TABLE_INDEX_MAX`, `FW_CLIP_LIMIT`, `TABLE_B_BITS`, and
   `fw_filter_law.rs` `RES_POSITION_SPAN`/`RES_POSITION_CENTRE`; checks table Q endpoints
   (`Q(0) = 0.5`, `Q(127) ~= 90.51`) and the max linear-map error (`<= 1.0` table index).
   When `bank0_CODE.bin` is present, also checks `FW_CLIP_LIMIT` against ORG core 2 `DM(0xC28DE)`.
5. `synth/sample_preset.rs`: parses `PRESET_AMP_DECAY_SEC` and checks it equals
   `ENV_DECAY_MS_TABLE[127] / 1000` parsed from `cbin/presets.rs` (Hold = 45 s).

Also prints a brief audit status for `synth/filter_gain.rs` and `synth/p_block.rs` (covered
by `tools/verify_spin_filter_gain.py` and `tools/verify_synth_pblock_strip.py`).

The `bank0_CODE.bin` check takes `--bank0`, `NS4_BANK0_CODE`, `NS4_ARM_CODE_166`, `NS4_ARM_CODE` or
`target/fw_unpacked/bank0_CODE.bin`. Without the file it is skipped, and under
`NS4_REQUIRE_IMAGES=1` the run fails.

No firmware bytes or disassembly are stored in this script (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import math
import os
import re
import statistics
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SYNTH_DIR = ROOT / "crates/nord-core/src/synth"
CBIN_DIR = ROOT / "crates/nord-core/src/cbin"
DATA_DIR = ROOT / "docs/research/data"

MEASURED_RS = SYNTH_DIR / "measured.rs"
P_STAGE_WORDS_RS = SYNTH_DIR / "p_stage_words.rs"
P_TABLE_RS = SYNTH_DIR / "p_table.rs"
P_WORDS_RS = SYNTH_DIR / "p_words.rs"
FW_FILTER_RS = SYNTH_DIR / "fw_filter.rs"
FW_FILTER_TABLES_RS = SYNTH_DIR / "fw_filter_tables.rs"
FW_FILTER_LAW_RS = SYNTH_DIR / "fw_filter_law.rs"
SAMPLE_PRESET_RS = SYNTH_DIR / "sample_preset.rs"
PRESETS_RS = CBIN_DIR / "presets.rs"

P_WORDS_CSV = DATA_DIR / "synth-p-words.csv"
TYPES_CSV = DATA_DIR / "synth-wave-types.csv"
ORACLE_CSV = DATA_DIR / "synth-osc-gain-oracle.csv"

DEFAULT_BANK0 = ROOT / "target/fw_unpacked/bank0_CODE.bin"
BANK0_ENV = ("NS4_BANK0_CODE", "NS4_ARM_CODE_166", "NS4_ARM_CODE")

ORG_IMAGE_INDEX = 2
ORG_CORE_INDEX = 1
FW_CLIP_LIMIT_DM = 0xC28DE


def _word_to_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0]


def _parse_num_const(src: str, name: str) -> float:
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*\w+\s*=\s*([0-9_.\-+eE]+)\s*;", src)
    if not m:
        raise ValueError(f"const {name} not found")
    return float(m.group(1).replace("_", ""))


def _parse_outer_cents(src: str) -> list[tuple[float, float]]:
    m = re.search(
        r"pub const SUPERSAW_OUTER_CENTS\s*:\s*\[\(f32,\s*f32\);\s*\d+\]\s*=\s*\[([^\]]+)\];",
        src,
        re.S,
    )
    if not m:
        raise ValueError("SUPERSAW_OUTER_CENTS not found")
    return [(float(d), float(c)) for d, c in re.findall(r"\(([0-9.]+),\s*([0-9.]+)\)", m.group(1))]


def _doc_text(src: str) -> str:
    return re.sub(r"\n[ \t]*//[/!] ?", " ", src)


def _cited(doc: str, pattern: str, what: str) -> tuple[str, ...]:
    m = re.search(pattern, doc)
    if not m:
        raise ValueError(f"measured.rs doc comment no longer cites {what}")
    return m.groups()


def _parse_p_table_rows(src: str) -> dict[str, tuple[float, float, float]]:
    out: dict[str, tuple[float, float, float]] = {}
    pat = re.compile(
        r"const\s+([A-Z0-9_]+)\s*:\s*PBlock\s*=\s*row\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)\s*\);"
    )
    for m in pat.finditer(src):
        out[m.group(1)] = (float(m.group(2)), float(m.group(3)), float(m.group(4)))
    return out


def _parse_p_words_rows(src: str) -> list[tuple[str, int, int]]:
    m = re.search(
        r"const ROWS:\s*\[\(PWave,\s*u8,\s*u8\);\s*\d+\]\s*=\s*\[(.*?)\];",
        src,
        re.S,
    )
    if not m:
        raise ValueError("ROWS not found in p_words.rs")
    return [
        (name, int(cat), int(wave))
        for name, cat, wave in re.findall(r"\(PWave::(\w+),\s*(\d+),\s*(\d+)\)", m.group(1))
    ]


def _parse_u32_table(src: str, name: str) -> list[int]:
    m = re.search(rf"\b{re.escape(name)}\s*:\s*\[u32;\s*\d+\]\s*=\s*\[([^\]]+)\]", src, re.S)
    if not m:
        raise ValueError(f"table {name} not found")
    return [int(x, 16) for x in re.findall(r"0x[0-9a-fA-F]+", m.group(1))]


def _parse_f32_table(src: str, name: str) -> list[float]:
    m = re.search(rf"\b{re.escape(name)}\s*:\s*\[f32;\s*\d+\]\s*=\s*\[([^\]]+)\]", src, re.S)
    if not m:
        raise ValueError(f"table {name} not found")
    return [float(x) for x in re.findall(r"[-+]?\d+(?:\.\d+)?", m.group(1))]


def _load_base_p_words(path: Path) -> dict[int, dict[int, int]]:
    out: dict[int, dict[int, int]] = {}
    with path.open(encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            if row["a"] == "0" and row["b"] == "0":
                out.setdefault(int(row["type"]), {})[int(row["p_index"])] = int(row["word"], 16)
    return out


def _load_analog_types(path: Path) -> dict[tuple[int, int], int]:
    out: dict[tuple[int, int], int] = {}
    with path.open(encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            if row["bank"] == "0":
                out[(int(row["cat"]), int(row["wave"]))] = int(row["type"])
    return out


def _load_oracle_u0(path: Path) -> dict[str, list[float]]:
    out: dict[str, list[float]] = {}
    with path.open(encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            if int(row["unison"]) == 0:
                out.setdefault(row["p_wave"], []).append(float(row["needed_row_gain"]))
    return {k: sorted(v) for k, v in out.items()}


def check_measured_supersaw(
    measured_src: str,
    p_stage_src: str,
    base_words: dict[int, dict[int, int]],
) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []

    voices = int(_parse_num_const(measured_src, "SUPERSAW_VOICES"))
    word_voices = int(_parse_num_const(p_stage_src, "WORD_VOICES"))
    outer_pts = _parse_outer_cents(measured_src)

    if voices != word_voices * 2:
        errors.append(
            f"measured.rs SUPERSAW_VOICES={voices} != 2 * WORD_VOICES ({word_voices * 2})"
        )

    super_types = sorted(t for t, blk in base_words.items() if -17 in blk)
    if not super_types:
        errors.append("no SUPER types with P[-17] found in synth-p-words.csv")
        return errors, notes

    doc = _doc_text(measured_src)
    count, first, last = _cited(
        doc, r"all (\d+) SUPER types \(`(\d+)\.\.=(\d+)`\)", "the SUPER type range"
    )
    (spacing_s,) = _cited(doc, r"spaced `([0-9.]+)` cents apart", "the cent spacing")
    (bound_s,) = _cited(doc, r"each within `([0-9.]+)` cents", "the spacing/symmetry bound")
    (w_err_s,) = _cited(doc, r"1/sqrt\(2\)` \(max err `([0-9.e\-]+)`\)", "the weight error")
    note_spacing, note_err, note_lo, note_hi, note_diff, note_audio = _cited(
        doc,
        r"uniformly at ([0-9.]+) cents \(max spacing err `([0-9.]+)` cents\) over "
        r"`(-[0-9.]+) \.\. \+([0-9.]+)` cents \(`\+([0-9.]+)` cents narrower per side than the "
        r"Detune 10\.0 audio reading `([0-9.]+)` cents",
        "the firmware divergence figures",
    )
    want_types = list(range(int(first), int(last) + 1))
    if super_types != want_types or len(want_types) != int(count):
        errors.append(f"SUPER types in the CSV {super_types} != cited {want_types} ({count})")

    # The cited figures are rounded to 3 significant digits.
    slack = 1.005
    spacing = float(spacing_s)
    bound = float(bound_s)
    max_w_err = 0.0
    max_spacing_err = 0.0
    max_sym_err = 0.0
    fw_outer = 0.0
    for t in super_types:
        blk = base_words[t]
        lanes = [[i for i in range(lo, lo + 8) if i in blk] for lo in (-32, -24)]
        ratio_idxs = lanes[0] + lanes[1]
        if len(ratio_idxs) != voices or any(len(lane) != word_voices for lane in lanes):
            errors.append(
                f"SUPER type {t} has {len(ratio_idxs)} ratio words in P[-32..-17], "
                f"SUPERSAW_VOICES={voices}"
            )
            continue
        weights = [_word_to_f32(blk[i]) for i in range(-16, -8) if i in blk]
        if len(weights) != 8:
            errors.append(f"SUPER type {t} has {len(weights)} weight words in P[-16..-9], want 8")
        else:
            w_err = max(abs(w - math.sqrt(0.5)) for w in weights)
            max_w_err = max(max_w_err, w_err)
            if w_err > float(w_err_s) * slack:
                errors.append(f"SUPER type {t} weights deviate from 1/sqrt(2) by {w_err:.2e}")
        cents = sorted(1200.0 * math.log2(_word_to_f32(blk[i])) for i in ratio_idxs)
        sp_err = max(abs(b - a - spacing) for a, b in zip(cents, cents[1:]))
        sym_err = max(abs(a + b) for a, b in zip(cents, reversed(cents)))
        max_spacing_err = max(max_spacing_err, sp_err)
        max_sym_err = max(max_sym_err, sym_err)
        fw_outer = max(abs(cents[0]), abs(cents[-1]))
        if sp_err > bound * slack:
            errors.append(f"SUPER type {t} spacing differs from {spacing}c by {sp_err:.4f}c")
        if sym_err > bound * slack:
            errors.append(f"SUPER type {t} is not symmetric about 0c (err {sym_err:.4f}c)")
        if any(abs(c) < 0.5 for c in cents):
            errors.append(f"SUPER type {t} unexpectedly contains a centre voice near 0 cents")
        if (
            abs(cents[0] - float(note_lo)) > float(note_err) * slack
            or abs(cents[-1] - float(note_hi)) > float(note_err) * slack
        ):
            errors.append(
                f"SUPER type {t} spans {cents[0]:.4f}..{cents[-1]:.4f}c, "
                f"cited {note_lo}..+{note_hi}c"
            )

    if float(note_spacing) != spacing or max_spacing_err > float(note_err) * slack:
        errors.append(
            f"divergence note cites {note_spacing}c spacing (err {note_err}c), "
            f"found {max_spacing_err:.4f}c error against {spacing}c"
        )
    meas_d10 = dict(outer_pts).get(10.0)
    if meas_d10 != float(note_audio) or abs(meas_d10 - float(note_hi) - float(note_diff)) > 1e-9:
        errors.append(
            f"divergence note cites {note_audio}c and +{note_diff}c, "
            f"SUPERSAW_OUTER_CENTS(10.0)={meas_d10}"
        )
    else:
        notes.append(
            f"SUPERSAW_OUTER_CENTS(10.0)={meas_d10:.2f}c vs base P[-32..-17] "
            f"+-{fw_outer:.2f}c (diff {meas_d10 - fw_outer:+.2f}c; max_w_err={max_w_err:.2e}, "
            f"max_spacing_err={max_spacing_err:.4f}c, max_sym_err={max_sym_err:.4f}c)"
        )
    return errors, notes


def check_p_table_and_words(
    p_table_src: str,
    p_words_src: str,
    base_words: dict[int, dict[int, int]],
    type_of: dict[tuple[int, int], int],
    oracle_u0: dict[str, list[float]],
) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []

    rows = _parse_p_table_rows(p_table_src)
    for required in ("SAW", "PULSE", "NOISE"):
        if required not in rows:
            errors.append(f"p_table.rs missing row {required}")
            return errors, notes

    saw_gain = rows["SAW"][0]
    pulse_gain = rows["PULSE"][0]
    noise_gain = rows["NOISE"][0]

    p16_saw = _word_to_f32(base_words[2][16])
    p16_noise = _word_to_f32(base_words[46][16])
    if abs(p16_saw - p16_noise) > 1e-6:
        errors.append(f"P[16] mismatch: saw={p16_saw}, noise={p16_noise}")
    if abs(noise_gain - saw_gain) > 1e-6:
        errors.append(f"NOISE.gain ({noise_gain}) != SAW.gain ({saw_gain})")

    sq_ratio = _word_to_f32(base_words[3][16]) / p16_saw
    pulse_ratio = pulse_gain / saw_gain
    sq_db = 20.0 * math.log10(pulse_ratio / sq_ratio)
    if abs(sq_db) > 0.5:
        errors.append(f"PULSE/SAW ratio differs from type 3 P[16] ratio by {sq_db:+.2f} dB")
    for wtype, label in ((4, "pulse33"), (5, "pulse10")):
        ratio = _word_to_f32(base_words[wtype][16]) / p16_saw
        diff_db = 20.0 * math.log10(pulse_ratio / ratio)
        notes.append(f"PULSE single-row vs {label} (type {wtype}): {diff_db:+.2f} dB (D2026)")

    gain_per_p16 = _parse_num_const(p_words_src, "GAIN_PER_P16")
    oracle_super_row = _parse_num_const(p_words_src, "ORACLE_SUPER_ROW")
    for name, cat, wave in _parse_p_words_rows(p_words_src):
        t = type_of.get((cat, wave))
        if t is None or t not in base_words:
            errors.append(f"p_words ROWS {name} ({cat},{wave}) missing base words")
            continue
        b = base_words[t]
        p16 = _word_to_f32(b[16])
        osc1 = _word_to_f32(b.get(-16, 0)) + _word_to_f32(b.get(-13, 0))
        eng = gain_per_p16 * p16 * osc1
        want = 0.28 if name == "PurePulse" else 0.4
        if abs(eng - want) > 1e-6:
            errors.append(f"p_words {name} engine_gain={eng:.6f}, want {want:.6f}")

    if "super" not in oracle_u0:
        errors.append("missing super unison=0 rows in synth-osc-gain-oracle.csv")
    else:
        want_super = gain_per_p16 * 0.25 * statistics.median(oracle_u0["super"])
        if abs(oracle_super_row - want_super) > 0.005:
            errors.append(
                f"ORACLE_SUPER_ROW={oracle_super_row}, expected {want_super:.6f} (> 0.005 err)"
            )

    return errors, notes


def check_fw_filter(
    fw_filter_src: str,
    tables_src: str,
    law_src: str,
) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []

    idx_max = int(_parse_num_const(fw_filter_src, "FW_TABLE_INDEX_MAX"))
    span = _parse_num_const(law_src, "RES_POSITION_SPAN")
    centre = _parse_num_const(law_src, "RES_POSITION_CENTRE")
    table_b = _parse_u32_table(tables_src, "TABLE_B_BITS")

    if len(table_b) != idx_max + 2:
        errors.append(f"TABLE_B_BITS len={len(table_b)} != FW_TABLE_INDEX_MAX + 2 ({idx_max + 2})")
        return errors, notes

    q0 = 1.0 / _word_to_f32(table_b[0])
    q127 = 1.0 / _word_to_f32(table_b[idx_max])
    if abs(q0 - 0.5) > 1e-4:
        errors.append(f"Q(0)={q0:.6f}, expected 0.5")
    if abs(q127 - 90.5115) > 0.1:
        errors.append(f"Q({idx_max})={q127:.4f}, expected ~90.51")

    max_idx_err = max(
        abs(min(centre + span * (k / idx_max - 0.5), idx_max + 0.999) - k)
        for k in range(idx_max + 1)
    )
    if max_idx_err > 1.0:
        errors.append(f"from_resonance max error {max_idx_err:.4f} > 1.0 table index")
    notes.append(
        f"fw_filter TablePos::from_resonance: Q=[{q0:.2f}, {q127:.2f}], "
        f"max_err vs fw_filter_law={max_idx_err:.3f} indices"
    )
    return errors, notes


def check_sample_preset(sample_preset_src: str, presets_src: str) -> list[str]:
    errors: list[str] = []
    decay_sec = _parse_num_const(sample_preset_src, "PRESET_AMP_DECAY_SEC")
    decay_table = _parse_f32_table(presets_src, "ENV_DECAY_MS_TABLE")
    hold_sec = decay_table[127] / 1000.0
    if abs(decay_sec - hold_sec) > 1e-6:
        errors.append(
            f"PRESET_AMP_DECAY_SEC={decay_sec} != ENV_DECAY_MS_TABLE[127]/1000 ({hold_sec})"
        )
    return errors


def check_bank0_clip_limit(bank0_path: Path, fw_filter_src: str) -> tuple[bool, str]:
    tools_dir = str(ROOT / "tools")
    if tools_dir not in sys.path:
        sys.path.insert(0, tools_dir)
    import ns4_dsp_images
    import ns4_dsp_ldr

    clip = _parse_num_const(fw_filter_src, "FW_CLIP_LIMIT")
    code_bytes = bank0_path.read_bytes()
    chain = ns4_dsp_images.find_chain(code_bytes)
    off, length = chain[ORG_IMAGE_INDEX]
    org_bytes = code_bytes[off : off + length]
    blocks, _ = ns4_dsp_ldr.parse_blocks(org_bytes)
    cores = ns4_dsp_ldr.split_cores(blocks)
    sram = ns4_dsp_ldr.sram_image(org_bytes, cores[ORG_CORE_INDEX])
    fw_word = struct.unpack_from("<I", sram, FW_CLIP_LIMIT_DM * 4)[0]
    fw_val = _word_to_f32(fw_word)
    want_word = struct.unpack("<I", struct.pack("<f", clip))[0]
    ok = fw_word == want_word
    return ok, f"DM(0x{FW_CLIP_LIMIT_DM:X})={fw_val:.6f} vs FW_CLIP_LIMIT={clip:.6f}"


def _resolve_bank0(explicit: Path | None) -> tuple[Path | None, bool]:
    if explicit is not None:
        return explicit, True
    for name in BANK0_ENV:
        env = os.environ.get(name, "").strip()
        if env:
            return Path(env), True
    if DEFAULT_BANK0.is_file():
        return DEFAULT_BANK0, False
    return None, False


def verify_all(
    *,
    measured_path: Path = MEASURED_RS,
    p_stage_words_path: Path = P_STAGE_WORDS_RS,
    p_table_path: Path = P_TABLE_RS,
    p_words_path: Path = P_WORDS_RS,
    fw_filter_path: Path = FW_FILTER_RS,
    fw_filter_tables_path: Path = FW_FILTER_TABLES_RS,
    fw_filter_law_path: Path = FW_FILTER_LAW_RS,
    sample_preset_path: Path = SAMPLE_PRESET_RS,
    presets_path: Path = PRESETS_RS,
    p_words_csv: Path = P_WORDS_CSV,
    types_csv: Path = TYPES_CSV,
    oracle_csv: Path = ORACLE_CSV,
    bank0_path: Path | None = None,
    bank0_required: bool = False,
) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    notes: list[str] = []

    base_words = _load_base_p_words(p_words_csv)
    type_of = _load_analog_types(types_csv)
    oracle_u0 = _load_oracle_u0(oracle_csv)

    e, n = check_measured_supersaw(
        measured_path.read_text(encoding="utf-8"),
        p_stage_words_path.read_text(encoding="utf-8"),
        base_words,
    )
    errors.extend(e)
    notes.extend(n)

    e, n = check_p_table_and_words(
        p_table_path.read_text(encoding="utf-8"),
        p_words_path.read_text(encoding="utf-8"),
        base_words,
        type_of,
        oracle_u0,
    )
    errors.extend(e)
    notes.extend(n)

    fw_filter_src = fw_filter_path.read_text(encoding="utf-8")
    e, n = check_fw_filter(
        fw_filter_src,
        fw_filter_tables_path.read_text(encoding="utf-8"),
        fw_filter_law_path.read_text(encoding="utf-8"),
    )
    errors.extend(e)
    notes.extend(n)

    errors.extend(
        check_sample_preset(
            sample_preset_path.read_text(encoding="utf-8"),
            presets_path.read_text(encoding="utf-8"),
        )
    )

    if bank0_path is not None:
        if not bank0_path.is_file():
            if bank0_required:
                errors.append(f"missing bank0_CODE.bin: {bank0_path}")
            else:
                notes.append(f"SKIP bank0_CODE.bin check (not found: {bank0_path})")
        else:
            ok, detail = check_bank0_clip_limit(bank0_path, fw_filter_src)
            if not ok:
                errors.append(f"bank0 FW_CLIP_LIMIT mismatch: {detail}")
            else:
                notes.append(f"bank0 FW_CLIP_LIMIT OK: {detail}")
    else:
        notes.append(f"SKIP bank0_CODE.bin check (not found: {DEFAULT_BANK0})")

    return errors, notes


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument(
        "--bank0",
        type=Path,
        default=None,
        help="Path to OS v1.66 bank0_CODE.bin (errors if explicitly passed and missing).",
    )
    args = ap.parse_args(argv)

    bank0_path, bank0_required = _resolve_bank0(args.bank0)
    if os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1":
        bank0_path, bank0_required = bank0_path or DEFAULT_BANK0, True
    errors, notes = verify_all(bank0_path=bank0_path, bank0_required=bank0_required)

    print(f"verify_core_synth_w18_provenance: {len(errors)} error(s), {len(notes)} note(s)")
    for note in notes:
        print(f"  NOTE: {note}")
    for err in errors:
        print(f"  ERROR: {err}", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
