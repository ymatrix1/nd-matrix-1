#!/usr/bin/env python3
"""Golden grid of the PURE sine, triangle and pulse stages for the Rust port (`synth/fw_pure.rs`).

    python tools/synth_stage_golden12.py <part> > crates/nord-core/src/synth/<file>

with `<part>` and `<file>` from `PARTS` (`sine_tri`, `pulse`, `sync`).

Derived values of the bit-exact models of `tools/synth_wave_model.py` (checked against the SHARC
oracle by `tools/synth_wave_oracle.py --stage 0x120CD0 / 0x121183 / 0x121B99`): one oscillator at
weight 1 and gain 1. Only derived values appear.
"""

from __future__ import annotations

import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import synth_stage_golden as g
import synth_stage_sync3 as sync3
import synth_wave_model as m

# VERIFIED (run): the ARM pulse words of PURE square, pulse 33 and pulse 10
# (`docs/research/data/synth-p-words.csv`, DM 0xC15AE).
PULSE_WORDS = (0x40000000, 0x2AAAAAC0, 0x0CCCCCD0)


# Start phases over the whole cycle, and increments (cycles per sample) below, within and above the
# fades: saw / triangle / pulse fade from 0.115 to 0.230, sine from 0.23 to 0.46.
STARTS = tuple((s << 29) + 0x01234500 for s in range(8))
INCREMENTS = (0.002, 0.01, 0.06, 0.15, 0.2, 0.3, 0.4, 0.47)


TAG = (
    "/// VERIFIED: bit-exact stage model (SHARC oracle 320 of 320 words), made by\n"
    "/// `tools/synth_stage_golden12.py`; checked by `tools/tests/test_synth_stage_golden12.py`.\n"
)


def rows(stage, pulse: int) -> list[tuple[int, int, int, int]]:  # noqa: ANN001
    """`(phase bits, increment bits, pulse word, sample bits)`: starts x increments x 4."""
    one, zero = m.f2u(1.0), m.f2u(0.0)
    out_rows = []
    for dt in INCREMENTS:
        for ph0 in STARTS:
            lane = m.Lane(
                pitch=m.f2u(2.0 * g.f32(dt)), phase1=ph0, phase2=0,
                shape_a=zero, shape_b=zero, ratio1=one, ratio2=one,
                weights=(zero, one, zero, zero), out_gain=one, pulse=pulse,
            )  # fmt: skip
            out, _, _ = stage([lane, lane])
            inc = m.fix(m.mul(m.ld(lane.pitch), m.ld(lane.ratio1)), 31)
            for k in range(1, 5):
                ph = ((ph0 + k * inc) & 0xFFFFFFFF) / 2**32
                out_rows.append((m.f2u(ph), m.f2u(inc / 2**32), pulse, out[0][k - 1]))
    return out_rows


# VERIFIED (run): the ARM pulse words of SYNC pulse 33 and 10 (same CSV, types 31 and 32).
SYNC_WORDS = (0x55555580, 0x73333300)


def sync_rows(pulse: int) -> list[tuple[int, int, int, int]]:
    """As `rows` for stage `0x122C5C` before its output high pass; the second column is the spread
    word (the increment is the fixed 0.01)."""
    one, zero, dt = m.f2u(1.0), m.f2u(0.0), g.INCREMENTS[1]
    out_rows = []
    for shape in (0.1, 0.5, 0.9):
        for s in range(3):
            ph0 = g.phase_word(s + 3)
            lane = m.Lane(
                pitch=m.f2u(2.0 * g.f32(dt)), phase1=ph0, phase2=0,
                shape_a=zero, shape_b=zero, ratio1=one, ratio2=one,
                weights=(zero, one, zero, zero), out_gain=one, spread=m.f2u(shape), pulse=pulse,
            )  # fmt: skip
            out, _, _ = sync3.stage_sync3([lane, lane], high_pass=False)
            inc = m.fix(m.mul(m.ld(lane.pitch), m.ld(lane.ratio1)), 31)
            for k in range(1, 5):
                ph = ((ph0 + k * inc) & 0xFFFFFFFF) / 2**32
                out_rows.append((m.f2u(ph), m.f2u(shape), pulse, out[0][k - 1]))
    return out_rows


# One generated file per part, to stay under the repository's file size rule.
PARTS = {
    "sine_tri": "tests_fw_stage_golden12.rs",
    "pulse": "tests_fw_stage_golden12_pulse.rs",
    "sync": "tests_fw_stage_golden12_sync.rs",
}


def tables(part: str) -> dict[str, dict[str, list[int]]]:
    """`{prefix: {column: words}}` of one part."""

    def columns(data: list[tuple[int, int, int, int]], names: tuple[str, ...]):
        return {n: [r[i] for r in data] for i, n in enumerate(names) if n}

    if part == "sine_tri":
        names = ("PHASE", "DT", "", "OUT")
        return {
            "SINE": columns(rows(m.stage_sine, 0), names),
            "TRI": columns(rows(m.stage_triangle, 0), names),
        }
    if part == "pulse":
        data = [r for w in PULSE_WORDS for r in rows(m.stage_pulse, w)]
        return {"PULSE": columns(data, ("PHASE", "DT", "", "OUT"))}
    data = [r for w in SYNC_WORDS for r in sync_rows(w)]
    return {"SYNC": columns(data, ("PHASE", "SHAPE", "WORD", "OUT"))}


def rust(part: str) -> str:
    parts = [
        f"//! Firmware parity of the PURE stages (`fw_pure.rs`), part `{part}`.\n"
        "//!\n"
        "//! Derived values only, made by `python tools/synth_stage_golden12.py <part> > <file>`\n"
        "//! from the bit-exact models (`docs/research/synth-pure-waves.md`).\n"
    ]
    made = tables(part)
    for prefix, columns in made.items():
        for name, words in columns.items():
            parts.append(TAG + g.words_rust(f"{prefix}_{name}", words))
    if part == "pulse":
        # the rows run in equal blocks, one per pulse word
        parts.append(TAG + g.words_rust("PULSE_WORDS", list(PULSE_WORDS)))
    if part == "sync":
        dt = m.f2u(g.INCREMENTS[1])
        parts.append(TAG + f"pub(super) const SYNC_DT: u32 = {dt:#010x};\n")
    first = next(iter(made))
    n = len(made[first]["OUT"])
    tail = (
        "\n#[test]\nfn golden_tables_have_the_documented_shape() {\n"
        f"    assert_eq!({first}_PHASE.len(), {n});\n"
        f"    assert!({first}_OUT.iter().all(|&w| f32::from_bits(w).is_finite()));\n}}\n"
    )
    return "\n".join(parts) + tail


if __name__ == "__main__":
    sys.stdout.write(rust(sys.argv[1]))
