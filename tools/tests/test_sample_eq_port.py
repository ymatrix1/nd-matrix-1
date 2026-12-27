"""The Rust port of the sample voice EQ (`synth/sample_eq/law.rs`) equals the Python models."""

from __future__ import annotations

import math
import re
import struct
from pathlib import Path

import arm_swept_bank_law as bank
import sample_eq_lle as eq

LAW = Path(__file__).resolve().parents[2] / "crates/nord-core/src/synth/sample_eq/law.rs"


def synthetic_rows() -> list[tuple[float, ...]]:
    """The rows of `SampleEqTables::synthetic` (`tables.rs`)."""

    def f32(x: float) -> float:
        return struct.unpack("<f", struct.pack("<f", x))[0]

    rows = []
    for row in range(6):
        out = []
        for i in range(128):
            t = f32(i / 127)
            out.append(f32([2 - t, 0.5 - 0.1 * t][row % 2] if row < 4 else 0.01 + 0.5 * t * t))
        rows.append(tuple(out))
    return rows


def test_the_rust_fixture_is_what_the_python_models_give():
    rows = synthetic_rows()
    gains = tuple(10 ** ((-20 + 40 * j / 127) / 20) for j in range(128))
    step, g = 52, 98
    tables = bank.build(
        (600.0, 900.0, 1200.0), (6.0, 4.0, 2.0), (-3.0, -3.0, -3.0), rows, gains, math.log
    )
    gain = eq.blend(
        eq.unpack_short(tables[0][step] & 0xFFFF), eq.unpack_short(tables[0][step] >> 16), g << 24
    )
    boost = int(not gain - 1.0 < 0.0)
    k = eq.unpack_short(tables[1][step] >> 16 if boost else tables[1][step] & 0xFFFF)
    damping = -eq.value(tables[4 if boost else 5][step])
    freq = eq.value(tables[2 if boost else 3][step])
    want = (eq.f32(eq.f32(gain - 1.0) * k), damping, freq)
    found = re.search(r"const PYTHON: \[f32; 3\] = \[([^\]]*)\];", LAW.read_text(encoding="utf-8"))
    got = [float(x.replace("_", "")) for x in found[1].split(",")]
    for a, b in zip(got, want, strict=True):
        assert math.isclose(a, b, rel_tol=2e-6), (got, want)
