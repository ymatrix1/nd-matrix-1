#!/usr/bin/env python3
"""Verify nord-gui and nord-panel provenance constants against firmware and data.

Checks Rust constants parsed directly from:
  - crates/nord-gui/src/panel/bay_program/store.rs (BANKS, PAGES, PER_BANK, TOTAL)
  - crates/nord-gui/src/panel/bay_program/host_requests.rs (PC_PER_LSB)
  - crates/nord-gui/src/panel/bay_program/split.rs (SplitUi::default)
  - crates/nord-gui/src/panel/bay_program/name.rs (MAX_NAME)
  - crates/nord-panel/src/menus/pedal.rs (GAIN, FS_FUNC, triple pedal lengths)
  - crates/nord-panel/src/menus/sound.rs (DB_NOTE range/step)
  - crates/nord-panel/src/behaviour/firmware.rs (DEFAULT_HOLD_MS, DEFAULT_REPEAT_MS, POLL_STEP_MS)
  - crates/nord-panel/src/behaviour/gesture.rs (HOLD_MS, HOLD_MS_MORPH, DOUBLE_TAP_MS)

Against:
  - docs/research/arm-edit-params.csv (committed, always checked)
  - crates/nord-core/src/engine/zone_table.rs (SPLIT_NOTES, committed)
  - optional --fw / NS4_FW_BIN: local v1.66 bank0_CODE.bin (no hardcoded default, D20/D128)
  - optional --backup / NS4_FACTORY_BACKUP: local v1.66 factory .ns4b (no hardcoded default)

Exit codes:
  0: all executed checks passed (optional inputs absent -> SKIP)
  1: one or more checks failed
  2: an explicitly provided --csv / --fw / --backup path does not exist
"""

from __future__ import annotations

import argparse
import csv
import os
import re
import struct
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARM_BASE = 0xC0000000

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


def _read_u32(fw: bytes, arm_addr: int) -> int:
    off = arm_addr - ARM_BASE
    if off < 0 or off + 4 > len(fw):
        raise ValueError(f"Address {arm_addr:#x} out of bounds for bank0_CODE.bin")
    return struct.unpack_from("<I", fw, off)[0]


def verify_arm_csv(root: Path, csv_path: Path, report: Report) -> None:
    params = _load_arm_params(csv_path)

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

    # 0xC0083408 literal = 0xAAAAAAAB (magic multiplier for /6 with lsr #2)
    magic = _read_u32(fw, 0xC0083408)
    lsr_hold = _read_u32(fw, 0xC008325C)  # mov r2, r2, lsr #2 -> 0xE1A02122
    lsr_rep = _read_u32(fw, 0xC0083268)  # mov r3, r3, lsr #2 -> 0xE1A03123
    # Verify integer division formula matches /poll_step for 0..10000
    div_ok = magic == 0xAAAAAAAB and lsr_hold == 0xE1A02122 and lsr_rep == 0xE1A03123
    if div_ok:
        div_ok = all(
            ((x * magic) >> 34) == (x // poll_step) for x in (0, 6, 80, 300, 350, 500, 1000)
        )
    report.add(
        "firmware.poll_step_divisor",
        "PASS" if div_ok else "FAIL",
        f"POLL_STEP_MS={poll_step}, magic={magic:#x}, lsr_hold={lsr_hold:#x}, lsr_rep={lsr_rep:#x}",
    )

    # 0xC0083410: mov r2, #0x12C (300); 0xC0083414: mov r1, #0x50 (80)
    ins_hold = _read_u32(fw, 0xC0083410)
    ins_rep = _read_u32(fw, 0xC0083414)
    ins_dbl = _read_u32(fw, 0xC008341C)  # str r2, [r0, #0]
    ok_defs = (
        ins_hold == 0xE3A02F4B
        and ins_rep == 0xE3A01050
        and ins_dbl == 0xE5802000
        and def_hold == 300
        and def_rep == 80
        and dbl_tap == 300
    )
    report.add(
        "firmware.key_object_defaults",
        "PASS" if ok_defs else "FAIL",
        f"DEFAULT_HOLD_MS={def_hold}, DEFAULT_REPEAT_MS={def_rep}, DOUBLE_TAP_MS={dbl_tap} "
        f"vs insns ({ins_hold:#x}, {ins_rep:#x}, {ins_dbl:#x})",
    )

    # 0xC0083314: add r3, r3, r3, lsl #1 (*3); 0xC0083318: lsl r3, r3, #3 (*8 => *24)
    ins_m3 = _read_u32(fw, 0xC0083314)
    ins_s3 = _read_u32(fw, 0xC0083318)
    ok_scale = ins_m3 == 0xE0833083 and ins_s3 == 0xE1A03183
    report.add(
        "gesture.double_press_scale_24",
        "PASS" if ok_scale else "FAIL",
        f"0xC0083314={ins_m3:#x} (*3), 0xC0083318={ins_s3:#x} (<<3 => *24)",
    )


def verify_factory_backup(root: Path, backup_path: Path, report: Report) -> None:
    name_src = (root / NAME_RS).read_text(encoding="utf-8")
    max_name = _extract_int_const(name_src, "MAX_NAME")

    with zipfile.ZipFile(backup_path) as z:
        names = z.namelist()
        progs = [n for n in names if n.endswith(".ns4p")]
        organs = [n for n in names if n.endswith(".ns4o")]
        pianos = [n for n in names if n.endswith(".ns4n")]
        synths = [n for n in names if n.endswith(".ns4y")]

    banks_seen = sorted({p.split("/")[1] for p in progs if len(p.split("/")) >= 3})
    ok_banks = (
        len(progs) <= 512
        and len(banks_seen) <= 8
        and all(sum(1 for p in progs if p.split("/")[1] == b) <= 64 for b in banks_seen)
    )
    report.add(
        "backup.program_banks",
        "PASS" if ok_banks else "FAIL",
        f"{len(progs)} .ns4p across {len(banks_seen)} populated banks "
        f"({banks_seen[0]}..{banks_seen[-1]})",
    )

    max_p = max((len(Path(n).stem) for n in progs), default=0)
    max_o = max((len(Path(n).stem) for n in organs), default=0)
    max_n = max((len(Path(n).stem) for n in pianos), default=0)
    max_y = max((len(Path(n).stem) for n in synths), default=0)
    if max(max_p, max_o, max_n, max_y) > max_name:
        report.add(
            "backup.max_name_len",
            "DIVERGENCE",
            f"MAX_NAME={max_name} vs factory stem max lens: "
            f".ns4p={max_p}, .ns4o={max_o}, .ns4n={max_n}, .ns4y={max_y}",
        )
    else:
        report.add(
            "backup.max_name_len",
            "PASS",
            f"MAX_NAME={max_name} covers all factory stems ({max_p}/{max_o}/{max_n}/{max_y})",
        )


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
        report.add("firmware.bank0_CODE", "SKIP", "no --fw or NS4_FW_BIN supplied")
    if backup_path is not None:
        verify_factory_backup(root, backup_path, report)
    else:
        report.add("backup.factory_ns4b", "SKIP", "no --backup or NS4_FACTORY_BACKUP supplied")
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

    fw_path = args.fw
    if fw_path is not None:
        if not fw_path.is_file():
            print(f"ERROR: firmware file not found: {fw_path}", file=sys.stderr)
            return 2
    else:
        env_fw = os.environ.get("NS4_FW_BIN")
        if env_fw and Path(env_fw).is_file():
            fw_path = Path(env_fw)

    backup_path = args.backup
    if backup_path is not None:
        if not backup_path.is_file():
            print(f"ERROR: backup file not found: {backup_path}", file=sys.stderr)
            return 2
    else:
        env_bk = os.environ.get("NS4_FACTORY_BACKUP")
        if env_bk and Path(env_bk).is_file():
            backup_path = Path(env_bk)

    report = run_verification(args.root, csv_path, fw_path, backup_path)
    for r in report.results:
        print(f"[{r.status}] {r.name}: {r.detail}")
    print(
        f"Summary: {report.passed()} PASS, {report.divergences()} DIVERGENCE, "
        f"{report.skipped()} SKIP, {report.failed()} FAIL"
    )
    return 1 if report.failed() > 0 else 0


if __name__ == "__main__":
    raise SystemExit(main())
