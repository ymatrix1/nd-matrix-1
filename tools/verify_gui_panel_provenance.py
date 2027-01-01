#!/usr/bin/env python3
"""Verify nord-gui and nord-panel provenance constants against firmware and data.

Reads the values from the Rust sources (constants, menu rows and the numbers their doc comments
state):
  - crates/nord-gui/src/panel/bay_program/store.rs (BANKS, PAGES, PER_BANK, factory bank counts)
  - crates/nord-gui/src/panel/bay_program/host_requests.rs (location total, PC_PER_LSB layout)
  - crates/nord-gui/src/panel/bay_program/split.rs (SplitUi::default)
  - crates/nord-gui/src/panel/bay_program/name.rs (MAX_NAME, factory stem lengths)
  - crates/nord-panel/src/menus/pedal.rs (GAIN, gain row defaults, FS_FUNC)
  - crates/nord-panel/src/menus/sound.rs (pedal noise / string resonance rows)
  - crates/nord-panel/src/behaviour/firmware.rs (default hold/repeat, POLL_STEP_MS, MORPH_KEYS)
  - crates/nord-panel/src/behaviour/gesture.rs (HOLD_MS, HOLD_MS_MORPH, DOUBLE_TAP_MS, the
    double-press scale its doc comment states)

Against:
  - docs/research/arm-edit-params.csv (committed, always checked)
  - crates/nord-core/src/engine/zone_table.rs (SPLIT_NOTES, committed)
  - v1.66 bank0_CODE.bin: --fw, else NS4_FW_BIN, else target/fw_unpacked/bank0_CODE.bin
  - v1.66 factory .ns4b: --backup, else NS4_FACTORY_BACKUP, else .reference/

Instructions are decoded into their fields; no firmware word is stored here.

Exit codes:
  0: all executed checks passed (optional inputs absent -> SKIP)
  1: one or more checks failed, or a check was skipped under NS4_REQUIRE_IMAGES=1
  2: an explicitly provided --csv / --fw / --backup path does not exist
"""

from __future__ import annotations

import argparse
import csv
import os
import re
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path

import arm_key_timing as kt
import arm_xref as ax

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FW = "target/fw_unpacked/bank0_CODE.bin"
DEFAULT_BACKUP = ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"

# VERIFIED: v1.66 addresses, decoded by this tool (`verify_firmware_bin`): the `add` of the
# double-press scale (the `lsl` follows it). The other addresses come from `arm_key_timing`.
SCALE_ADD = 0xC0083314
SETTER_WORDS = 12  # instructions of the setter that are searched

STORE_RS = "crates/nord-gui/src/panel/bay_program/store.rs"
HOST_REQ_RS = "crates/nord-gui/src/panel/bay_program/host_requests.rs"
SPLIT_RS = "crates/nord-gui/src/panel/bay_program/split.rs"
NAME_RS = "crates/nord-gui/src/panel/bay_program/name.rs"
PEDAL_MENU_RS = "crates/nord-panel/src/menus/pedal.rs"
SOUND_MENU_RS = "crates/nord-panel/src/menus/sound.rs"
FW_BEHAV_RS = "crates/nord-panel/src/behaviour/firmware.rs"
GESTURE_RS = "crates/nord-panel/src/behaviour/gesture.rs"
ZONE_TABLE_RS = "crates/nord-core/src/engine/zone_table.rs"
DEFAULT_CSV = "docs/research/arm-edit-params.csv"


@dataclass
class CheckResult:
    name: str
    status: str  # "PASS", "FAIL", "SKIP", "DIVERGENCE"
    detail: str


@dataclass
class Report:
    results: list[CheckResult] = field(default_factory=list)

    def add(self, name: str, status: str, detail: str) -> None:
        self.results.append(CheckResult(name=name, status=status, detail=detail))

    def passed(self) -> int:
        return sum(1 for r in self.results if r.status == "PASS")

    def failed(self) -> int:
        return sum(1 for r in self.results if r.status == "FAIL")

    def skipped(self) -> int:
        return sum(1 for r in self.results if r.status == "SKIP")

    def divergences(self) -> int:
        return sum(1 for r in self.results if r.status == "DIVERGENCE")


def _extract_int_const(src: str, name: str) -> int:
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*(?:u8|u16|u32|usize|i32)\s*=\s*(\d+)\s*;", src
    )
    if not m:
        raise ValueError(f"Could not parse integer const {name}")
    return int(m.group(1))


def _extract_f32_tuple(src: str, name: str) -> tuple[float, float, float]:
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\(f32,\s*f32,\s*f32\)\s*=\s*"
        r"\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)\s*\)\s*;",
        src,
    )
    if not m:
        raise ValueError(f"Could not parse f32 tuple const {name}")
    return (float(m.group(1)), float(m.group(2)), float(m.group(3)))


def _extract_str_slice_len(src: str, name: str) -> int:
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*&\[&str\]\s*=\s*&\[(.*?)\]\s*;", src, re.S)
    if not m:
        raise ValueError(f"Could not parse string slice const {name}")
    return len(re.findall(r'"[^"]*"', m.group(1)))


def _extract_split_notes_table(src: str) -> list[int]:
    m = re.search(r"\bconst\s+SPLIT_NOTES\s*:\s*\[u8;\s*11\]\s*=\s*\[([^\]]+)\]\s*;", src)
    if not m:
        raise ValueError("Could not parse SPLIT_NOTES")
    return [int(x.strip()) for x in m.group(1).split(",") if x.strip()]


def _extract_split_default(src: str) -> dict[str, object]:
    m_on = re.search(r"\bon\s*:\s*(true|false)\s*,", src)
    m_en = re.search(r"\benabled\s*:\s*\[(true|false),\s*(true|false),\s*(true|false)\]\s*,", src)
    m_notes = re.search(r"\bnotes\s*:\s*\[(\d+),\s*(\d+),\s*(\d+)\]\s*,", src)
    m_pt = re.search(r"\bpoint\s*:\s*(\d+)\s*,", src)
    m_xf = re.search(
        r"\bxfade\s*:\s*\[\s*CrossfadeWidth::(\w+),\s*CrossfadeWidth::(\w+),\s*CrossfadeWidth::(\w+),?\s*\]",
        src,
    )
    if not (m_on and m_en and m_notes and m_pt and m_xf):
        raise ValueError("Could not parse SplitUi::default()")
    return {
        "on": m_on.group(1) == "true",
        "enabled": [m_en.group(i) == "true" for i in (1, 2, 3)],
        "notes": [int(m_notes.group(i)) for i in (1, 2, 3)],
        "point": int(m_pt.group(1)),
        "xfade": [m_xf.group(i) for i in (1, 2, 3)],
    }


def _load_arm_params(csv_path: Path) -> dict[str, dict[str, str]]:
    with csv_path.open(encoding="utf-8", newline="") as f:
        return {row["name"]: row for row in csv.DictReader(f)}


def _doc_text(src: str) -> str:
    """The comment lines of `src` joined, so a sentence may wrap."""
    lines = re.findall(r"^\s*//[/!]?(.*)$", src, re.M)
    return " ".join(" ".join(lines).split())


def _doc_match(src: str, pattern: str) -> re.Match[str]:
    m = re.search(pattern, _doc_text(src))
    if not m:
        raise ValueError(f"Could not find doc text {pattern!r}")
    return m


def _word(fw: bytes, addr: int) -> int:
    off = addr - ax.LOAD_BASE
    if off < 0 or off + 4 > len(fw):
        raise ValueError(f"Address {addr:#x} out of bounds for bank0_CODE.bin")
    return ax.word_at(fw, off)


def _setter_divisors(fw: bytes) -> tuple[int, list[int]]:
    """(multiplier, right shifts) of the setter: `umull` by a literal, then `lsr #n`."""
    magic = 0
    shifts: list[int] = []
    for i in range(SETTER_WORDS):
        addr = kt.SETTER + 4 * i
        insn = _word(fw, addr)
        lit = ax.decode_ldr_literal(insn, addr)
        if lit is not None:
            magic = ax.literal_value(fw, lit, ax.LOAD_BASE) or 0
        elif insn & 0x0FEF0070 == 0x01A00020:  # MOV rd, rm, LSR #imm
            shifts.append((insn >> 7) & 0x1F)
    return magic, shifts


def _press_scale(fw: bytes, addr: int) -> int:
    """Factor of `add r, r, r, lsl #a` followed by `mov r, r, lsl #b`, or 0 for another pair."""
    add, lsl = _word(fw, addr), _word(fw, addr + 4)
    reg = (add >> 12) & 0xF
    if add & 0x0FE00070 != 0x00800000 or {(add >> 16) & 0xF, add & 0xF} != {reg}:
        return 0
    if lsl & 0x0FEF0070 != 0x01A00000 or {(lsl >> 12) & 0xF, lsl & 0xF} != {reg}:
        return 0
    return (1 + (1 << ((add >> 7) & 0x1F))) << ((lsl >> 7) & 0x1F)


def verify_arm_csv(root: Path, csv_path: Path, report: Report) -> None:
    params = _load_arm_params(csv_path)

    # 0. every "`Edt_name` (`0xID`)" in the tagged sources is the CSV id
    ids: list[str] = []
    wrong: list[str] = []
    for rel in (STORE_RS, PEDAL_MENU_RS, SOUND_MENU_RS):
        doc = _doc_text((root / rel).read_text(encoding="utf-8"))
        for name, ident in re.findall(r"`(Edt_\w+)` \(`(0x[0-9a-fA-F]+)`\)", doc):
            ids.append(name)
            if name not in params or int(ident, 16) != int(params[name]["id"], 16):
                wrong.append(f"{name}={ident}")
    report.add(
        "csv.parameter_ids",
        "FAIL" if wrong or not ids else "PASS",
        f"{len(ids)} ids named in doc comments; wrong: {wrong}",
    )

    # 1. Program store BANKS / PER_BANK / TOTAL
    store_src = (root / STORE_RS).read_text(encoding="utf-8")
    banks = _extract_int_const(store_src, "BANKS")
    pages = _extract_int_const(store_src, "PAGES")
    per_bank = _extract_int_const(store_src, "PER_BANK")
    p_pos = params["Edt_Program_kPos"]
    p_imp = params["Edt_Program_kImportFocus"]
    fw_total = int(p_pos["max"]) - int(p_pos["min"]) + 1
    imp_total = int(p_imp["max"]) - int(p_imp["min"]) + 1
    computed_total = banks * per_bank
    ok = (
        pages == 8
        and per_bank == 64
        and computed_total == fw_total == 512
        and imp_total == fw_total
    )
    report.add(
        "store.BANKS_TOTAL",
        "PASS" if ok else "FAIL",
        f"BANKS={banks}, PAGES={pages}, PER_BANK={per_bank}, total={computed_total} "
        f"vs Edt_Program_kPos=[{p_pos['min']},{p_pos['max']}] ({fw_total}) "
        f"and Edt_Program_kImportFocus=[{p_imp['min']},{p_imp['max']}] ({imp_total})",
    )

    host_src = (root / HOST_REQ_RS).read_text(encoding="utf-8")
    doc_total = int(_doc_match(host_src, r"Total of (\d+) locations")[1])
    report.add(
        "host_requests.location_total",
        "PASS" if doc_total == fw_total else "FAIL",
        f"doc total={doc_total} vs Edt_Program_kPos ({fw_total})",
    )
    per_lsb = _extract_int_const(host_src, "PC_PER_LSB")
    m_lsb = re.search(r"bank_lsb\.min\((\d+)\)", host_src)
    if not m_lsb:
        raise ValueError("Could not parse the Program bank LSB clamp")
    lsbs = int(m_lsb.group(1)) + 1
    report.add(
        "host_requests.pc_layout",
        "PASS" if lsbs * per_lsb == fw_total else "FAIL",
        f"{lsbs} LSB values * PC_PER_LSB={per_lsb} vs {fw_total} locations "
        "(consistency only; the arithmetic is ASSUMED)",
    )

    # 2. SplitUi::default() vs Edt_Com_kSplit* + SPLIT_NOTES
    split_src = (root / SPLIT_RS).read_text(encoding="utf-8")
    zone_src = (root / ZONE_TABLE_RS).read_text(encoding="utf-8")
    split_def = _extract_split_default(split_src)
    split_notes = _extract_split_notes_table(zone_src)

    fw_on = int(params["Edt_Com_kSplitEnabled"]["default"]) == 1
    fw_en = [
        int(params["Edt_Com_kSplitEnabledLow"]["default"]) == 1,
        int(params["Edt_Com_kSplitEnabledMid"]["default"]) == 1,
        int(params["Edt_Com_kSplitEnabledHigh"]["default"]) == 1,
    ]
    fw_pt = int(params["Edt_Com_kSplitPointFocus"]["default"])
    fw_xf = [
        int(params["Edt_Com_kSplitWidthLow"]["default"]),
        int(params["Edt_Com_kSplitWidthMid"]["default"]),
        int(params["Edt_Com_kSplitWidthHigh"]["default"]),
    ]
    ok_split = (
        split_def["on"] == fw_on
        and split_def["enabled"] == fw_en
        and split_def["point"] == fw_pt
        and fw_xf == [0, 0, 0]
        and split_def["xfade"] == ["Off", "Off", "Off"]
    )
    report.add(
        "split.default_flags",
        "PASS" if ok_split else "FAIL",
        f"on={split_def['on']} (fw {fw_on}), enabled={split_def['enabled']} (fw {fw_en}), "
        f"point={split_def['point']} (fw {fw_pt}), xfade={split_def['xfade']} (fw {fw_xf})",
    )

    cited = re.findall(r"`SPLIT_NOTES\[(\d+)\]` = (\d+)", _doc_text(split_src))
    report.add(
        "split.cited_notes",
        "PASS" if cited and all(split_notes[int(i)] == int(v) for i, v in cited) else "FAIL",
        f"doc cites {cited}",
    )

    fw_pos_mid = int(params["Edt_Com_kSplitPosMid"]["default"])
    fw_note_mid = split_notes[fw_pos_mid]
    notes = split_def["notes"]
    assert isinstance(notes, list)
    report.add(
        "split.default_mid_note",
        "PASS" if notes[1] == fw_note_mid else "FAIL",
        f"notes[1]={notes[1]} vs SPLIT_NOTES[{fw_pos_mid}]={fw_note_mid}",
    )

    fw_pos_low = int(params["Edt_Com_kSplitPosLow"]["default"])
    fw_pos_high = int(params["Edt_Com_kSplitPosHigh"]["default"])
    fw_note_low = split_notes[fw_pos_low]
    fw_note_high = split_notes[fw_pos_high]
    if notes[0] != fw_note_low or notes[2] != fw_note_high:
        report.add(
            "split.default_low_high_notes",
            "DIVERGENCE",
            f"notes[0]={notes[0]} vs fw SPLIT_NOTES[{fw_pos_low}]={fw_note_low} "
            f"(err={notes[0] - fw_note_low:+d} st); "
            f"notes[2]={notes[2]} vs fw SPLIT_NOTES[{fw_pos_high}]={fw_note_high} "
            f"(err={notes[2] - fw_note_high:+d} st)",
        )
    else:
        report.add(
            "split.default_low_high_notes",
            "PASS",
            f"notes[0]={notes[0]}, notes[2]={notes[2]} match firmware defaults",
        )

    # 3. menus/pedal.rs: GAIN tuple & FS_FUNC length
    pedal_src = (root / PEDAL_MENU_RS).read_text(encoding="utf-8")
    gain_lo, gain_hi, gain_step = _extract_f32_tuple(pedal_src, "GAIN")
    fs_len = _extract_str_slice_len(pedal_src, "FS_FUNC")
    expr_gain = params["Edt_Sys_kPedalExpressionGain"]
    swell_gain = params["Edt_Sys_kPedalSwellGain"]
    fs1 = params["Edt_Sys_kPedalFootSwitch1Func"]
    fs2 = params["Edt_Sys_kPedalFootSwitch2Func"]
    fw_gain_count = int(expr_gain["max"]) - int(expr_gain["min"]) + 1
    fw_swell_count = int(swell_gain["max"]) - int(swell_gain["min"]) + 1
    fw_fs1_count = int(fs1["max"]) - int(fs1["min"]) + 1
    fw_fs2_count = int(fs2["max"]) - int(fs2["min"]) + 1
    ok_pedal_range = (
        gain_lo == 1.0
        and gain_hi == 10.0
        and int(expr_gain["default"]) == 0
        and int(swell_gain["default"]) == 0
        and fw_gain_count == 10
        and fw_swell_count == 10
    )
    report.add(
        "pedal.gain_range_default",
        "PASS" if ok_pedal_range else "FAIL",
        f"GAIN=({gain_lo},{gain_hi}), "
        f"fw expr=[{expr_gain['min']},{expr_gain['max']}] def={expr_gain['default']}, "
        f"swell=[{swell_gain['min']},{swell_gain['max']}] def={swell_gain['default']}",
    )
    if gain_step != 1.0:
        report.add(
            "pedal.gain_step",
            "DIVERGENCE",
            f"GAIN step={gain_step} vs firmware 10 integer steps [0..9] (step=1.0)",
        )
    else:
        report.add("pedal.gain_step", "PASS", "GAIN step=1.0 matches firmware")

    rows = re.findall(r'"(pedal\.\d\.\w+_gain)",\s*"Gain",\s*GAIN,\s*([0-9.]+)\s*,', pedal_src)
    want = {
        "pedal.1.ctrl_gain": gain_lo + int(expr_gain["default"]),
        "pedal.2.swell_gain": gain_lo + int(swell_gain["default"]),
    }
    got = {name: float(value) for name, value in rows}
    report.add(
        "pedal.gain_row_default",
        "PASS" if got == want else "FAIL",
        f"row defaults {got} vs GAIN lower bound + firmware default index {want}",
    )

    ok_fs = fs_len == fw_fs1_count == fw_fs2_count == 10
    report.add(
        "pedal.fs_func_count",
        "PASS" if ok_fs else "FAIL",
        f"FS_FUNC len={fs_len} vs fw FS1={fw_fs1_count}, FS2={fw_fs2_count}",
    )

    # 4. menus/sound.rs: Pedal noise & String res dB range/default vs step
    sound_src = (root / SOUND_MENU_RS).read_text(encoding="utf-8")
    m_noise = re.search(
        r'"sound\.2\.piano_pedal_noise",\s*"[^"]*",\s*\(\s*(-?[0-9.]+),\s*(-?[0-9.]+),\s*([0-9.]+)\s*\),\s*(-?[0-9.]+)',
        sound_src,
    )
    m_res = re.search(
        r'"sound\.3\.piano_string_res",\s*"[^"]*",\s*\(\s*(-?[0-9.]+),\s*(-?[0-9.]+),\s*([0-9.]+)\s*\),\s*(-?[0-9.]+)',
        sound_src,
    )
    if not (m_noise and m_res):
        raise ValueError("Could not parse sound.2 / sound.3 tuples")
    p_noise = params["Edt_Sys_kPedalNoiseLevel"]
    p_res = params["Edt_Sys_kStringResonanceLevel"]
    ok_sound = (
        float(m_noise.group(1)) == float(p_noise["min"])
        and float(m_noise.group(2)) == float(p_noise["max"])
        and float(m_noise.group(4)) == float(p_noise["default"])
        and float(m_res.group(1)) == float(p_res["min"])
        and float(m_res.group(2)) == float(p_res["max"])
        and float(m_res.group(4)) == float(p_res["default"])
    )
    report.add(
        "sound.noise_res_range_default",
        "PASS" if ok_sound else "FAIL",
        f"noise=({m_noise.group(1)},{m_noise.group(2)}) def={m_noise.group(4)} "
        f"vs fw [{p_noise['min']},{p_noise['max']}] def={p_noise['default']}; "
        f"res=({m_res.group(1)},{m_res.group(2)}) def={m_res.group(4)} "
        f"vs fw [{p_res['min']},{p_res['max']}] def={p_res['default']}",
    )
    noise_step = float(m_noise.group(3))
    res_step = float(m_res.group(3))
    if noise_step != 1.0 or res_step != 1.0:
        report.add(
            "sound.noise_res_step",
            "DIVERGENCE",
            f"UI step=({noise_step}, {res_step}) dB vs "
            "firmware integer steps [-6..6] (step=1.0 dB)",
        )
    else:
        report.add("sound.noise_res_step", "PASS", "UI step=1.0 dB matches firmware")


def verify_firmware_bin(root: Path, fw_path: Path, report: Report) -> None:
    fw = fw_path.read_bytes()
    behav_src = (root / FW_BEHAV_RS).read_text(encoding="utf-8")
    gest_src = (root / GESTURE_RS).read_text(encoding="utf-8")

    poll_step = _extract_int_const(behav_src, "POLL_STEP_MS")
    def_hold = _extract_int_const(behav_src, "DEFAULT_HOLD_MS")
    def_rep = _extract_int_const(behav_src, "DEFAULT_REPEAT_MS")
    dbl_tap = _extract_int_const(gest_src, "DOUBLE_TAP_MS")
    hold = _extract_int_const(gest_src, "HOLD_MS")
    hold_morph = _extract_int_const(gest_src, "HOLD_MS_MORPH")

    magic, shifts = _setter_divisors(fw)
    div_ok = len(shifts) == 2 and all(
        (x * magic) >> (32 + n) == x // poll_step for n in shifts for x in range(0, 2001)
    )
    report.add(
        "firmware.poll_step_divisor",
        "PASS" if div_ok else "FAIL",
        f"POLL_STEP_MS={poll_step} vs the setter's multiply and shifts {shifts}",
    )

    try:
        defs = kt.decode_defaults(fw)
    except (KeyError, IndexError):
        defs = {}
    ok_defs = defs == {"hold_ms": def_hold, "repeat_ms": def_rep, "double_tap_word": dbl_tap}
    report.add(
        "firmware.key_object_defaults",
        "PASS" if ok_defs else "FAIL",
        f"DEFAULT_HOLD_MS={def_hold}, DEFAULT_REPEAT_MS={def_rep}, DOUBLE_TAP_MS={dbl_tap} "
        f"vs decoded {defs}",
    )

    try:
        table = kt.decode_table(fw)
    except (KeyError, IndexError):
        table = []
    m = _doc_match(gest_src, r"hold of (\d+) of the (\d+) keys")
    count, total = int(m[1]), int(m[2])
    got = sum(1 for t in table if t.hold_ms == hold)
    report.add(
        "gesture.hold_ms",
        "PASS" if (got, len(table)) == (count, total) else "FAIL",
        f"HOLD_MS={hold}: {got} of {len(table)} keys, doc says {count} of {total}",
    )
    m_keys = re.search(r"const MORPH_KEYS: \[u8; 3\] = \[([^\]]+)\];", behav_src)
    if not m_keys:
        raise ValueError("Could not parse MORPH_KEYS")
    morph = sorted(int(x) for x in m_keys.group(1).split(",") if x.strip())
    got_keys = sorted(t.key for t in table if t.hold_ms == hold_morph)
    report.add(
        "gesture.hold_ms_morph",
        "PASS" if got_keys == morph else "FAIL",
        f"HOLD_MS_MORPH={hold_morph}: keys {got_keys} vs MORPH_KEYS {morph}",
    )

    doc_scale = int(_doc_match(gest_src, r"scales it by (\d+)")[1])
    scale = _press_scale(fw, SCALE_ADD)
    report.add(
        "gesture.double_press_scale",
        "PASS" if scale == doc_scale else "FAIL",
        f"doc says {doc_scale}, decoded {scale}",
    )


def verify_factory_backup(root: Path, backup_path: Path, report: Report) -> None:
    store_src = (root / STORE_RS).read_text(encoding="utf-8")
    name_src = (root / NAME_RS).read_text(encoding="utf-8")
    max_name = _extract_int_const(name_src, "MAX_NAME")

    with zipfile.ZipFile(backup_path) as z:
        names = z.namelist()
        progs = [n for n in names if n.endswith(".ns4p")]
        organs = [n for n in names if n.endswith(".ns4o")]
        pianos = [n for n in names if n.endswith(".ns4n")]
        synths = [n for n in names if n.endswith(".ns4y")]

    banks_seen = sorted({p.split("/")[1] for p in progs if len(p.split("/")) >= 3})
    m = _doc_match(
        store_src,
        r"populates (\d+) banks \(`(Bank \w)`\.\.`(Bank \w)`, (\d+) programs each = (\d+)",
    )
    n_banks, first, last, each, total = int(m[1]), m[2], m[3], int(m[4]), int(m[5])
    per_bank = [sum(1 for p in progs if p.split("/")[1] == b) for b in banks_seen]
    ok_banks = (
        len(banks_seen) == n_banks
        and banks_seen[:1] == [first]
        and banks_seen[-1:] == [last]
        and per_bank == [each] * n_banks
        and len(progs) == total
        and n_banks <= _extract_int_const(store_src, "BANKS")
        and each <= _extract_int_const(store_src, "PER_BANK")
    )
    report.add(
        "backup.program_banks",
        "PASS" if ok_banks else "FAIL",
        f"{len(progs)} .ns4p in banks {banks_seen} ({per_bank}); doc says "
        f"{n_banks} banks {first}..{last}, {each} each, {total}",
    )

    lens = {
        ext: max((len(Path(n).stem) for n in found), default=0)
        for ext, found in (("ns4p", progs), ("ns4n", pianos), ("ns4y", synths), ("ns4o", organs))
    }
    cited = {e: int(v) for e, v in re.findall(r"`\.(ns4\w)` = (\d+)", _doc_text(name_src))}
    if cited != lens:
        report.add("backup.max_name_len", "FAIL", f"doc says {cited}, factory stems are {lens}")
    elif max(lens.values()) > max_name:
        report.add(
            "backup.max_name_len",
            "DIVERGENCE",
            f"MAX_NAME={max_name} vs factory stem max lengths {lens}",
        )
    else:
        report.add("backup.max_name_len", "PASS", f"MAX_NAME={max_name} covers {lens}")


def run_verification(
    root: Path,
    csv_path: Path,
    fw_path: Path | None,
    backup_path: Path | None,
) -> Report:
    report = Report()
    verify_arm_csv(root, csv_path, report)
    if fw_path is not None:
        verify_firmware_bin(root, fw_path, report)
    else:
        report.add("firmware.bank0_CODE", "SKIP", f"no --fw, NS4_FW_BIN or {DEFAULT_FW}")
    if backup_path is not None:
        verify_factory_backup(root, backup_path, report)
    else:
        report.add(
            "backup.factory_ns4b", "SKIP", "no --backup, NS4_FACTORY_BACKUP or .reference backup"
        )
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="Repository root")
    parser.add_argument("--csv", type=Path, default=None, help="Path to arm-edit-params.csv")
    parser.add_argument("--fw", type=Path, default=None, help="Path to v1.66 bank0_CODE.bin")
    parser.add_argument("--backup", type=Path, default=None, help="Path to factory .ns4b backup")
    args = parser.parse_args(argv)

    csv_path = args.csv if args.csv is not None else args.root / DEFAULT_CSV
    if not csv_path.is_file():
        print(f"ERROR: CSV file not found: {csv_path}", file=sys.stderr)
        return 2

    paths: list[Path | None] = []
    for label, explicit, env, default in (
        ("firmware", args.fw, "NS4_FW_BIN", DEFAULT_FW),
        ("backup", args.backup, "NS4_FACTORY_BACKUP", DEFAULT_BACKUP),
    ):
        if explicit is not None:
            if not explicit.is_file():
                print(f"ERROR: {label} file not found: {explicit}", file=sys.stderr)
                return 2
            paths.append(explicit)
            continue
        path = Path(os.environ.get(env) or args.root / default)
        paths.append(path if path.is_file() else None)
    fw_path, backup_path = paths

    report = run_verification(args.root, csv_path, fw_path, backup_path)
    for r in report.results:
        print(f"[{r.status}] {r.name}: {r.detail}")
    print(
        f"Summary: {report.passed()} PASS, {report.divergences()} DIVERGENCE, "
        f"{report.skipped()} SKIP, {report.failed()} FAIL"
    )
    if report.skipped() and os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1":
        print("ERROR: NS4_REQUIRE_IMAGES=1 and a check was skipped", file=sys.stderr)
        return 1
    return 1 if report.failed() > 0 else 0


if __name__ == "__main__":
    raise SystemExit(main())
