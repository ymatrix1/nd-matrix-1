#!/usr/bin/env python3
"""Direct verifier for Synth Wave 15 provenance promotions against v1.66 ARM/SHARC images.

Parses constants directly from `crates/nord-core/src/synth/*.rs` and verifies:
1. Committed ARM/LLE oracle datasets (always run, no vendor files needed):
   - `arp_gate.rs`: all 72 steps of `docs/research/data/arp-fw-events-a16.json` match
     `FIRMWARE_E_FRACTION` (2400 / 3600 = 2/3).
   - `hw_saw.rs`: bare saw probes of `docs/research/data/synth-osc-stage-rate-probes.csv` match
     the LLE within 0.15 dB on the 9-18 kHz air share and 0.35 dB on harmonics below 17 kHz.
     This checks the committed CSV only and does not run the Rust model, so the
     `SawModel::FirmwareStage` tag stays `EMPIRICAL`.
   - `fw_osc_ctrl.rs`: destination-1 rows of `docs/research/data/synth-lfo-arm-words.csv` match
     `LFO_OFFSET` and `SPREAD_DEPTH_SCALE`.
2. Local v1.66 ARM image and SHARC post-boot SRAMs (clean SKIP when absent):
   - `bank0_CODE.bin`: `arp_gate` boot grid `0xC02BC1A0`, `fw_vibrato` 31-word delay tables
     `0xC027A928`/`0xC027A9A4` (`delay_sec = 0.1 * D` for `D = 1..=30`), `gain_dezip` timer
     literals `0xC00699B4`/`0xC0069B48`, and `SY_FRAME_RATE_HZ` literal `0xC01BF74C`.
   - `ORG/core2_sram.bin`: `fw_strip_cutoff` full 156-entry table `DM(0xB0BA2 + i)`
     (`i = -50..=105`), `FW_CUTOFF_CLIP` at `DM(0xC1479)`, `fw_lfo` `SMOOTH_COEF` at `DM(0xC13AA)`,
     and `fw_sine_hp` `HP_COEF` at `DM(0xC22DA)`.
   - `PNO/core1_sram.bin`: `fw_lfo` `SH_SEEDS` at `DM(0xB0110, 0xB0112, 0xB0114)`.

Only derived errors and pass/fail/skip status are printed; no firmware bytes are stored (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SYNTH_DIR = ROOT / "crates/nord-core/src/synth"
DATA_DIR = ROOT / "docs/research/data"

CODE_BASE = 0xC000_0000
ARP_BOOT_GRID_OFF = 0x2B_C1A0
VIB_START_TABLE = 0xC027_A928
VIB_STEP_TABLE = 0xC027_A9A4
TIMER_LDR_SITES = (0xC006_99B4, 0xC006_9B48)
SY_RATE_LITERAL_OFF = 0x1B_F74C
SY_RATE_EXPECTED_BITS = 0x4729_8A58
STRIP_TABLE_BASE = 0xB_0BA2
STRIP_CLIP_DM = 0xC_1479
LFO_SMOOTH_DM = 0xC_13AA
LFO_SEED_DMS = (0xB_0110, 0xB_0112, 0xB_0114)
SINE_HP_DM = 0xC_22DA
PASS_HZ = 43_402.344 / 2.0


def _strip_num(s: str) -> str:
    return s.strip().replace("_", "")


def parse_rust_f32_or_expr(text: str, name: str) -> float:
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*f(?:32|64)\s*=\s*([^;]+);", text)
    if not m:
        raise ValueError(f"Missing const {name}")
    expr = _strip_num(m.group(1))
    bits = re.fullmatch(r"f32::from_bits\(0x([0-9a-fA-F]+)\)", expr)
    if bits:
        return struct.unpack("<f", struct.pack("<I", int(bits.group(1), 16)))[0]
    frac = re.fullmatch(r"([0-9.eE+-]+)\s*/\s*([0-9.eE+-]+)", expr)
    if frac:
        return float(frac.group(1)) / float(frac.group(2))
    return float(expr)


def parse_rust_u32_const(text: str, name: str, as_bits: bool = False) -> int:
    if as_bits:
        m = re.search(
            rf"\bconst\s+{re.escape(name)}\s*:\s*f32\s*=\s*f32::from_bits\((0x[0-9a-fA-F_]+)\);",
            text,
        )
        if m:
            return int(_strip_num(m.group(1)), 16)
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*(?:u32|i32)\s*=\s*(0x[0-9a-fA-F_]+|[0-9_]+);", text
    )
    if not m:
        raise ValueError(f"Missing const {name}")
    return int(_strip_num(m.group(1)), 0)


def parse_rust_array_f32(text: str, name: str, count: int) -> list[float]:
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\[f32;\s*{count}\]\s*=\s*\[([^\]]+)\];", text
    )
    if not m:
        raise ValueError(f"Missing array const {name}: [f32; {count}]")
    vals = [float(_strip_num(x)) for x in m.group(1).split(",") if x.strip()]
    if len(vals) != count:
        raise ValueError(f"Expected {count} values for {name}, got {len(vals)}")
    return vals


def parse_rust_array_u32(text: str, name: str, count: int) -> list[int]:
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\[u32;\s*{count}\]\s*=\s*\[([^\]]+)\];", text
    )
    if not m:
        raise ValueError(f"Missing array const {name}: [u32; {count}]")
    vals = [int(_strip_num(x), 0) for x in m.group(1).split(",") if x.strip()]
    if len(vals) != count:
        raise ValueError(f"Expected {count} values for {name}, got {len(vals)}")
    return vals


def load_constants(synth_dir: Path = SYNTH_DIR) -> dict[str, object]:
    arp_gate = (synth_dir / "arp_gate.rs").read_text(encoding="utf-8")
    strip_cut = (synth_dir / "fw_strip_cutoff.rs").read_text(encoding="utf-8")
    vibrato = (synth_dir / "fw_vibrato.rs").read_text(encoding="utf-8")
    lfo = (synth_dir / "fw_lfo.rs").read_text(encoding="utf-8")
    sine_hp = (synth_dir / "fw_sine_hp.rs").read_text(encoding="utf-8")
    osc_ctrl = (synth_dir / "fw_osc_ctrl.rs").read_text(encoding="utf-8")
    gain_dezip = (synth_dir / "gain_dezip.rs").read_text(encoding="utf-8")
    return {
        "arp_e_fraction": parse_rust_f32_or_expr(arp_gate, "FIRMWARE_E_FRACTION"),
        "strip_clip": parse_rust_u32_const(strip_cut, "FW_CUTOFF_CLIP"),
        "strip_base": parse_rust_f32_or_expr(strip_cut, "R_BASE"),
        "strip_step": parse_rust_f32_or_expr(strip_cut, "R_STEP"),
        "strip_max": parse_rust_f32_or_expr(strip_cut, "R_MAX"),
        "vib_fade": parse_rust_array_f32(vibrato, "FADE", 4),
        "lfo_smooth_bits": parse_rust_u32_const(lfo, "SMOOTH_COEF"),
        "lfo_seeds": parse_rust_array_u32(lfo, "SH_SEEDS", 3),
        "sine_hp_bits": parse_rust_u32_const(sine_hp, "HP_COEF", as_bits=True),
        "osc_lfo_offset": parse_rust_f32_or_expr(osc_ctrl, "LFO_OFFSET"),
        "osc_spread_scale": parse_rust_f32_or_expr(osc_ctrl, "SPREAD_DEPTH_SCALE"),
        "control_tick_hz": parse_rust_f32_or_expr(gain_dezip, "CONTROL_TICK_HZ"),
    }


def check_arp_events(consts: dict[str, object], data_dir: Path = DATA_DIR) -> tuple[bool, str]:
    target = float(consts["arp_e_fraction"])
    data = json.loads((data_dir / "arp-fw-events-a16.json").read_text(encoding="utf-8"))
    ratios: list[float] = []
    for run in data["runs"]:
        for layer in ("A", "C"):
            evs = [e for e in run["events"] if e["ev"] == "listener" and e["layer"] == layer]
            ons = [int(e["t"]) for e in evs if e["type"] == 1]
            offs = [int(e["t"]) for e in evs if e["type"] == 0]
            for t_on in ons:
                next_offs = [t for t in offs if t > t_on]
                next_ons = [t for t in ons if t > t_on]
                if next_offs and next_ons:
                    ratios.append((next_offs[0] - t_on) / (next_ons[0] - t_on))
    if not ratios:
        return False, "arp_events: no steps found"
    max_err = max(abs(r - target) for r in ratios)
    ok = max_err < 1e-6
    return ok, f"arp_events: {len(ratios)} steps, max |gate/step - {target:.6f}| = {max_err:.2e}"


def check_saw_stage_rate(data_dir: Path = DATA_DIR) -> tuple[bool, str]:
    with (data_dir / "synth-osc-stage-rate-probes.csv").open(encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    h_cols = [
        ("h2_dbfs", 2),
        ("h3_dbfs", 3),
        ("h9_dbfs", 9),
        ("h19_dbfs", 19),
        ("h35_dbfs", 35),
        ("h49_dbfs", 49),
        ("h61_dbfs", 61),
        ("h65_dbfs", 65),
    ]
    max_air = 0.0
    max_harm = 0.0
    checked_harm = 0
    for case in ("saw", "saw96", "saw113", "saw116", "saw120"):
        sw = next(r for r in rows if r["case"] == case and r["side"] == "switch")
        ll = next(r for r in rows if r["case"] == case and r["side"] == "lle")
        f0 = float(sw["f0_hz"])
        max_air = max(max_air, abs(float(sw["air_db"]) - float(ll["air_db"])))
        sw_h1 = float(sw["h1_dbfs"])
        ll_h1 = float(ll["h1_dbfs"])
        for col, n in h_cols:
            if n * f0 < 17_000.0 and sw[col] and ll[col]:
                rs = float(sw[col]) - sw_h1
                rl = float(ll[col]) - ll_h1
                max_harm = max(max_harm, abs(rs - rl))
                checked_harm += 1
    ok = max_air <= 0.15 and max_harm <= 0.35 and checked_harm >= 12
    return (
        ok,
        f"hw_saw_stage_rate: 5 saw cases, {checked_harm} harmonics <17 kHz, "
        f"max |air diff|={max_air:.2f} dB, max |harm diff|={max_harm:.2f} dB",
    )


def check_osc_ctrl_arm_words(
    consts: dict[str, object], data_dir: Path = DATA_DIR
) -> tuple[bool, str]:
    lfo_offset = float(consts["osc_lfo_offset"])
    spread_scale = float(consts["osc_spread_scale"])
    max_err = 0.0
    rows_checked = 0
    with (data_dir / "synth-lfo-arm-words.csv").open(encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            if row["dst"] != "1":
                continue
            amt = float(row["amt"])
            val = struct.unpack("<f", struct.pack("<I", int(row["word"], 16)))[0]
            if row["dm_word"] == "0xc13a9":
                max_err = max(max_err, abs(val - lfo_offset))
                rows_checked += 1
            elif row["dm_word"] == "0xe02f0":
                want = spread_scale * amt / 127.0
                max_err = max(max_err, abs(val - want))
                rows_checked += 1
    ok = rows_checked >= 8 and max_err < 1e-7
    return ok, f"fw_osc_ctrl_arm_words: {rows_checked} rows, max err={max_err:.2e}"


def _arm_literal_u32(code: bytes, addr: int) -> int:
    off = addr - CODE_BASE
    word = struct.unpack_from("<I", code, off)[0]
    imm12 = word & 0xFFF
    sign = 1 if (word >> 23) & 1 else -1
    target = (addr + 8 + sign * imm12) - CODE_BASE
    return struct.unpack_from("<I", code, target)[0]


def check_arm_image(consts: dict[str, object], code_path: Path) -> list[tuple[str, bool, str]]:
    code = code_path.read_bytes()
    results: list[tuple[str, bool, str]] = []

    # 1. arp_gate boot grid @ 0xC02BC1A0
    count = struct.unpack_from("<I", code, ARP_BOOT_GRID_OFF)[0]
    p0 = struct.unpack_from("<I", code, ARP_BOOT_GRID_OFF + 8)[0]
    p1 = struct.unpack_from("<I", code, ARP_BOOT_GRID_OFF + 16)[0]
    p2 = struct.unpack_from("<I", code, ARP_BOOT_GRID_OFF + 24)[0]
    frac = p1 / p2 if p2 else 0.0
    err = abs(frac - float(consts["arp_e_fraction"]))
    results.append(
        (
            "arm_arp_boot_grid",
            count == 8 and p0 == 0 and err < 1e-5,
            f"count={count}, p0={p0}, p1={p1:#x}, p2={p2:#x}, frac={frac:.8f}, err={err:.2e}",
        )
    )

    # 2. fw_vibrato 31-word delay tables @ 0xC027A928 / 0xC027A9A4
    fade = list(consts["vib_fade"])
    starts = struct.unpack_from("<31i", code, VIB_START_TABLE - CODE_BASE)
    steps = struct.unpack_from("<31I", code, VIB_STEP_TABLE - CODE_BASE)
    worst_start = 0.0
    worst_step = 0.0
    zero_entry = False
    for d in range(1, 31):
        if steps[d] == 0 or starts[d] == 0:
            zero_entry = True
            continue
        fade_s = fade[0] + d * (fade[1] + d * (fade[2] + d * fade[3]))
        want_step = (1 << 26) / (fade_s * PASS_HZ)
        want_start = -((1 << 25) + want_step * d * 0.1 * PASS_HZ)
        worst_step = max(worst_step, abs(want_step - steps[d]) / steps[d])
        worst_start = max(worst_start, abs(want_start - starts[d]) / abs(starts[d]))
    results.append(
        (
            "arm_vibrato_delay_tables",
            (not zero_entry) and worst_start < 5e-5 and worst_step < 2e-4,
            f"D=1..30 max rel err start={worst_start:.2e}, step={worst_step:.2e}",
        )
    )

    # 3. gain_dezip timer rate literals
    want_hz = int(round(float(consts["control_tick_hz"])))
    vals = [_arm_literal_u32(code, site) for site in TIMER_LDR_SITES]
    results.append(
        (
            "arm_control_tick_hz",
            all(v == want_hz for v in vals),
            f"sites={[hex(s) for s in TIMER_LDR_SITES]} vals={vals} want={want_hz}",
        )
    )

    # 4. SY_FRAME_RATE_HZ literal
    sy_bits = struct.unpack_from("<I", code, SY_RATE_LITERAL_OFF)[0]
    results.append(
        (
            "arm_sy_frame_rate_literal",
            sy_bits == SY_RATE_EXPECTED_BITS,
            f"@0xC0{SY_RATE_LITERAL_OFF:06X}: {sy_bits:#010x} want={SY_RATE_EXPECTED_BITS:#010x}",
        )
    )
    return results


def check_sharc_srams(
    consts: dict[str, object], org2_path: Path, pno1_path: Path
) -> list[tuple[str, bool, str]]:
    org2 = org2_path.read_bytes()
    pno1 = pno1_path.read_bytes()
    results: list[tuple[str, bool, str]] = []

    def dm_u32(buf: bytes, addr: int) -> int:
        return struct.unpack_from("<I", buf, addr * 4)[0]

    def dm_f32(buf: bytes, addr: int) -> float:
        return struct.unpack_from("<f", buf, addr * 4)[0]

    # 1. fw_strip_cutoff full 156-entry table DM(0xB0BA2 + i), i = -50..=105
    base = float(consts["strip_base"])
    step = float(consts["strip_step"])
    rmax = float(consts["strip_max"])
    max_err = 0.0
    worst_i = 0
    for i in range(-50, 106):
        got = max(0.0, min(rmax, base + step * i))
        want = dm_f32(org2, STRIP_TABLE_BASE + i)
        err = abs(got - want)
        if err > max_err:
            max_err = err
            worst_i = i
    clip_got = dm_u32(org2, STRIP_CLIP_DM)
    clip_want = int(consts["strip_clip"])
    results.append(
        (
            "sharc_strip_cutoff_table",
            max_err < 1.1e-6 and clip_got == clip_want,
            f"i=-50..105 (156 entries) max_err={max_err:.3e} at i={worst_i}, "
            f"clip={clip_got:#010x} want={clip_want:#010x}",
        )
    )

    # 2. fw_lfo SMOOTH_COEF
    sm_got = dm_u32(org2, LFO_SMOOTH_DM)
    sm_want = int(consts["lfo_smooth_bits"])
    results.append(
        (
            "sharc_lfo_smooth_coef",
            sm_got == sm_want,
            f"DM({LFO_SMOOTH_DM:#x})={sm_got:#010x} want={sm_want:#010x}",
        )
    )

    # 3. fw_sine_hp HP_COEF
    hp_got = dm_u32(org2, SINE_HP_DM)
    hp_want = int(consts["sine_hp_bits"])
    results.append(
        (
            "sharc_sine_hp_coef",
            hp_got == hp_want,
            f"DM({SINE_HP_DM:#x})={hp_got:#010x} want={hp_want:#010x}",
        )
    )

    # 4. fw_lfo SH_SEEDS in PNO core 1
    seeds_got = [dm_u32(pno1, a) for a in LFO_SEED_DMS]
    seeds_want = list(consts["lfo_seeds"])
    results.append(
        (
            "sharc_lfo_sh_seeds",
            seeds_got == seeds_want,
            f"got={[hex(x) for x in seeds_got]} want={[hex(x) for x in seeds_want]}",
        )
    )
    return results


def default_local_paths() -> tuple[Path, Path, Path]:
    fw_dir = Path(
        os.environ.get("NS4_FW_UNPACKED", r"C:\dev\nord-stage-4-emulator\target\fw_unpacked")
    )
    lle_dir = Path(os.environ.get("NS4_LLE_DIR", r"C:\dev\nord-stage-4-emulator\.reference\lle166"))
    return (
        fw_dir / "bank0_CODE.bin",
        lle_dir / "ORG/core2_sram.bin",
        lle_dir / "PNO/core1_sram.bin",
    )


def run_all(
    synth_dir: Path = SYNTH_DIR,
    data_dir: Path = DATA_DIR,
    code_path: Path | None = None,
    org2_path: Path | None = None,
    pno1_path: Path | None = None,
) -> tuple[bool, list[str]]:
    consts = load_constants(synth_dir)
    lines: list[str] = []
    all_ok = True

    for label, (ok, msg) in [
        ("arp_events", check_arp_events(consts, data_dir)),
        ("hw_saw_stage_rate", check_saw_stage_rate(data_dir)),
        ("fw_osc_ctrl_arm_words", check_osc_ctrl_arm_words(consts, data_dir)),
    ]:
        lines.append(f"[{'PASS' if ok else 'FAIL'}] {label}: {msg}")
        all_ok &= ok

    if code_path and code_path.is_file():
        for label, ok, msg in check_arm_image(consts, code_path):
            lines.append(f"[{'PASS' if ok else 'FAIL'}] {label}: {msg}")
            all_ok &= ok
    else:
        lines.append("[SKIP] arm_image: bank0_CODE.bin not available")

    if org2_path and org2_path.is_file() and pno1_path and pno1_path.is_file():
        for label, ok, msg in check_sharc_srams(consts, org2_path, pno1_path):
            lines.append(f"[{'PASS' if ok else 'FAIL'}] {label}: {msg}")
            all_ok &= ok
    else:
        lines.append("[SKIP] sharc_srams: ORG/core2_sram.bin or PNO/core1_sram.bin not available")

    return all_ok, lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--code", type=Path, default=None, help="Path to v1.66 bank0_CODE.bin")
    ap.add_argument("--org2", type=Path, default=None, help="Path to ORG/core2_sram.bin")
    ap.add_argument("--pno1", type=Path, default=None, help="Path to PNO/core1_sram.bin")
    ap.add_argument(
        "--no-default-local", action="store_true", help="Skip default local image paths"
    )
    args = ap.parse_args(argv)

    def_code, def_org2, def_pno1 = default_local_paths()
    code_path = (
        args.code if args.code is not None else (None if args.no_default_local else def_code)
    )
    org2_path = (
        args.org2 if args.org2 is not None else (None if args.no_default_local else def_org2)
    )
    pno1_path = (
        args.pno1 if args.pno1 is not None else (None if args.no_default_local else def_pno1)
    )

    ok, lines = run_all(code_path=code_path, org2_path=org2_path, pno1_path=pno1_path)
    for line in lines:
        print(line)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
