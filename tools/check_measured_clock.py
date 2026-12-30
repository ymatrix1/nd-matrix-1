#!/usr/bin/env python3
"""Check `synth/measured.rs` and `midi_clock.rs` provenance tags against firmware facts.

Compares constants in `crates/nord-core/src/synth/measured.rs` and
`crates/nord-core/src/midi_clock.rs` with:

- `crates/nord-core/src/midi_clock/fw.rs` (`TICK_HZ`, `BPM_TICKS` -> `CLOCKS_PER_BEAT = 24`)
- `crates/nord-core/src/synth/fw_vibrato.rs` (firmware full depth `127 * 100 / 128` cents)
- `crates/nord-core/src/synth/fw_cutoff_env.rs` and
  `docs/research/data/synth-cutoff-terms-oracle.csv` (filter envelope `127` semitones)
- `crates/nord-core/src/synth_tables.rs` (`LFO_PITCH_SEMITONES` taper, max `48` semitones)
- Optional local OS v1.66 `bank0_CODE.bin` (real-time MIDI jump table base `0xF8` at `0xC008D584`)

No firmware bytes or disassembly are stored here (D20/D128). Only numeric comparisons and
pass/fail status are printed.

Usage:
    uv run python tools/check_measured_clock.py [--bank0 path/to/bank0_CODE.bin]
"""

from __future__ import annotations

import argparse
import csv
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BANK0 = ROOT / "target/fw_unpacked/bank0_CODE.bin"

# Real-time MIDI jump table (0xF8..=0xFF) in OS v1.66 `bank0_CODE.bin` (load base 0xC0000000).
MIDI_RT_TABLE_OFF = 0x8D584
MIDI_RT_COUNT = 8
MIDI_RT_BASE = 0xF8
MIDI_RT_LOAD_ADDR = 0xC0000000
MIDI_RT_CODE_END = 0xC0540000

# Two pass coefficients measured on the full LLE machine (docs/research/synth-osc-env-pitch.md s7).
LLE_OSC_DECAY_PASS_HZ = 21_701.0
LLE_OSC_DECAY_SAMPLES: tuple[tuple[float, float], ...] = (
    (1050.0, 0.999799),
    (288.0, 0.999264),
)


def _read_const_num(text: str, name: str) -> float:
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*\w+\s*=\s*([^;]+);", text)
    if not m:
        raise ValueError(f"constant {name} not found")
    expr = m.group(1).strip().replace("_", "")
    if expr.startswith("0x") or expr.startswith("0X"):
        return float(int(expr, 16))
    if "/" in expr:
        num, den = expr.split("/", 1)
        return float(num) / float(den)
    return float(expr)


def _read_lfo_pitch_table(text: str) -> list[float]:
    m = re.search(r"LFO_PITCH_SEMITONES\s*:\s*\[f32;\s*128\]\s*=\s*\[([^\]]+)\]", text, re.S)
    if not m:
        raise ValueError("LFO_PITCH_SEMITONES table not found")
    vals = [float(x) for x in re.findall(r"[-+]?\d+(?:\.\d+)?", m.group(1))]
    if len(vals) != 128:
        raise ValueError(f"expected 128 entries in LFO_PITCH_SEMITONES, got {len(vals)}")
    return vals


def check_env_decay_tau(measured_rs: str) -> dict[str, object]:
    """Compare ENV_DECAY_TAU_FRACTION_MEASURED against 1 / ln(100) and LLE pass coefficients."""
    measured = _read_const_num(measured_rs, "ENV_DECAY_TAU_FRACTION_MEASURED")
    exact = 1.0 / math.log(100.0)
    err = measured - exact
    rel_pct = err / exact * 100.0
    lle_errs = []
    for decay_ms, coeff_a in LLE_OSC_DECAY_SAMPLES:
        tau_ms = 1000.0 / ((1.0 - coeff_a) * LLE_OSC_DECAY_PASS_HZ)
        frac = tau_ms / decay_ms
        lle_errs.append((decay_ms, frac, frac - exact))
    ok = abs(err) < 1e-4 and all(abs(d) < 2e-3 for _, _, d in lle_errs)
    return {
        "name": "ENV_DECAY_TAU_FRACTION_MEASURED",
        "ok": ok,
        "measured": measured,
        "fw": exact,
        "err": err,
        "rel_pct": rel_pct,
        "lle_errs": lle_errs,
    }


def check_clocks_per_beat(midi_clock_rs: str, fw_rs: str) -> dict[str, object]:
    """Verify CLOCKS_PER_BEAT matches firmware TICK_HZ * 60 / BPM_TICKS."""
    cpb = _read_const_num(midi_clock_rs, "CLOCKS_PER_BEAT")
    tick_hz = _read_const_num(fw_rs, "TICK_HZ")
    bpm_ticks = _read_const_num(fw_rs, "BPM_TICKS")
    fw_cpb = tick_hz * 60.0 / bpm_ticks
    err = cpb - fw_cpb
    return {
        "name": "CLOCKS_PER_BEAT",
        "ok": abs(err) < 1e-9,
        "measured": cpb,
        "fw": fw_cpb,
        "err": err,
    }


def check_timing_clock_table(
    bank0: bytes, midi_clock_rs: str, table_off: int = MIDI_RT_TABLE_OFF
) -> dict[str, object]:
    """Verify the v1.66 jump table gives the Rust `TIMING_CLOCK` byte a distinct handler."""
    if len(bank0) < table_off + MIDI_RT_COUNT * 4:
        return {"name": "TIMING_CLOCK", "ok": False, "reason": "image too short"}
    entries = struct.unpack_from(f"<{MIDI_RT_COUNT}I", bank0, table_off)
    in_code = all(MIDI_RT_LOAD_ADDR <= addr < MIDI_RT_CODE_END for addr in entries)
    byte = int(_read_const_num(midi_clock_rs, "TIMING_CLOCK"))
    slot = byte - MIDI_RT_BASE
    if not 0 <= slot < MIDI_RT_COUNT:
        return {"name": "TIMING_CLOCK", "ok": False, "reason": f"0x{byte:02X} is not real-time"}
    # The handler must differ from the undefined/no-op slots 0xF9 (slot 1) and 0xFD (slot 5).
    f8_addr = entries[slot]
    noop_1, noop_5 = entries[1], entries[5]
    distinct = f8_addr != noop_1 and f8_addr != noop_5
    return {
        "name": "TIMING_CLOCK",
        "ok": in_code and distinct,
        "byte": byte,
        "f8_addr": f8_addr,
        "noop_same": noop_1 == noop_5,
    }


def check_divergences(
    measured_rs: str,
    fw_vibrato_rs: str,
    fw_cutoff_env_rs: str,
    synth_tables_rs: str,
    cutoff_oracle_csv: Path,
) -> list[dict[str, object]]:
    """Report EMPIRICAL measured.rs constants that diverge from firmware laws (no value edits)."""
    vib_scale = _read_const_num(measured_rs, "VIBRATO_DEPTH_SCALE_MEASURED")
    cents_per_step = _read_const_num(fw_vibrato_rs, "CENTS_PER_STEP")
    full_source = _read_const_num(fw_vibrato_rs, "FULL_SOURCE")
    engine_full_cents = _read_const_num(fw_vibrato_rs, "ENGINE_FULL_CENTS")
    fw_vib_cents = full_source * cents_per_step
    fw_vib_scale = fw_vib_cents / engine_full_cents

    filt_oct = _read_const_num(measured_rs, "FILTER_ENV_OCTAVES_MEASURED")
    fw_env_st = _read_const_num(fw_cutoff_env_rs, "FW_ENV_FULL_SEMITONES")
    fw_filt_oct = fw_env_st / 12.0
    env_rows = 0
    max_oracle_err = 0.0
    with cutoff_oracle_csv.open(encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            if row["kind"] == "env":
                env_rows += 1
                max_oracle_err = max(max_oracle_err, abs(float(row["error"])))

    osc_oct = _read_const_num(measured_rs, "OSC_ENV_PITCH_OCTAVES_MEASURED")
    table = _read_lfo_pitch_table(synth_tables_rs)
    pos = 0.55 * 127.0
    idx = int(pos)
    fw_at_55 = table[idx] + (table[idx + 1] - table[idx]) * (pos - idx)
    meas_at_55 = 0.55 * osc_oct * 12.0

    return [
        {
            "name": "VIBRATO_DEPTH_SCALE_MEASURED",
            "measured": vib_scale,
            "measured_cents": vib_scale * engine_full_cents,
            "fw": fw_vib_scale,
            "fw_cents": fw_vib_cents,
            "diff_cents": vib_scale * engine_full_cents - fw_vib_cents,
            "rel_pct": (vib_scale - fw_vib_scale) / fw_vib_scale * 100.0,
        },
        {
            "name": "FILTER_ENV_OCTAVES_MEASURED",
            "measured_oct": filt_oct,
            "fw_oct": fw_filt_oct,
            "diff_oct": filt_oct - fw_filt_oct,
            "oracle_env_rows": env_rows,
            "oracle_max_err_st": max_oracle_err,
        },
        {
            "name": "OSC_ENV_PITCH_OCTAVES_MEASURED",
            "measured_full_oct": osc_oct,
            "fw_full_oct": table[-1] / 12.0,
            "diff_full_oct": osc_oct - table[-1] / 12.0,
            "measured_at_55_st": meas_at_55,
            "fw_at_55_st": fw_at_55,
            "diff_at_55_st": meas_at_55 - fw_at_55,
        },
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bank0", type=Path, default=DEFAULT_BANK0)
    args = parser.parse_args(argv)

    measured_rs = (ROOT / "crates/nord-core/src/synth/measured.rs").read_text(encoding="utf-8")
    midi_clock_rs = (ROOT / "crates/nord-core/src/midi_clock.rs").read_text(encoding="utf-8")
    fw_rs = (ROOT / "crates/nord-core/src/midi_clock/fw.rs").read_text(encoding="utf-8")
    fw_vibrato_rs = (ROOT / "crates/nord-core/src/synth/fw_vibrato.rs").read_text(encoding="utf-8")
    fw_cutoff_env_rs = (ROOT / "crates/nord-core/src/synth/fw_cutoff_env.rs").read_text(
        encoding="utf-8"
    )
    synth_tables_rs = (ROOT / "crates/nord-core/src/synth_tables.rs").read_text(encoding="utf-8")
    cutoff_csv = ROOT / "docs/research/data/synth-cutoff-terms-oracle.csv"

    all_ok = True
    decay = check_env_decay_tau(measured_rs)
    all_ok &= bool(decay["ok"])
    print(
        f"[{'PASS' if decay['ok'] else 'FAIL'}] {decay['name']}: "
        f"{decay['measured']:.4f} vs 1/ln(100)={decay['fw']:.8f} "
        f"(err {decay['err']:+.8f}, {decay['rel_pct']:+.4f}%)"
    )

    cpb = check_clocks_per_beat(midi_clock_rs, fw_rs)
    all_ok &= bool(cpb["ok"])
    print(
        f"[{'PASS' if cpb['ok'] else 'FAIL'}] {cpb['name']}: "
        f"{cpb['measured']:.0f} vs fw {cpb['fw']:.0f} (err {cpb['err']:+.1f})"
    )

    if args.bank0.is_file():
        tc = check_timing_clock_table(args.bank0.read_bytes(), midi_clock_rs)
        all_ok &= bool(tc["ok"])
        detail = (
            tc["reason"]
            if "reason" in tc
            else f"0x{tc['byte']:02X} slot -> {tc['f8_addr']:#x} "
            f"(undefined slots match={tc['noop_same']})"
        )
        print(f"[{'PASS' if tc['ok'] else 'FAIL'}] {tc['name']}: {detail}")
    else:
        print(f"[SKIP] TIMING_CLOCK: {args.bank0} not present")

    divs = check_divergences(
        measured_rs, fw_vibrato_rs, fw_cutoff_env_rs, synth_tables_rs, cutoff_csv
    )
    for d in divs:
        print(f"[DIVERGENCE] {d['name']}: {d}")

    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
