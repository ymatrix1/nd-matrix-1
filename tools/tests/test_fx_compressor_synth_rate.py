"""The metric of `fx_compressor_synth_rate` on synthetic data (no firmware)."""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import fx_compressor_synth_rate as tool  # noqa: E402


def test_gain_and_difference_of_a_known_gain() -> None:
    x = np.sin(np.arange(640) * 0.3)
    a, energy = tool.gain_db(x, 0.5 * x, 64)
    b, _ = tool.gain_db(x, 0.25 * x, 64)
    assert np.allclose(a, -6.0206, atol=1e-3)
    d = tool.difference(a, b, energy)
    assert abs(d["mean"] + 6.0206) < 1e-3 and abs(d["max"] - 6.0206) < 1e-3


def test_silent_blocks_are_left_out_and_the_band_cuts_high_content() -> None:
    x = np.concatenate([np.zeros(64), np.ones(64)])
    a, energy = tool.gain_db(x, x, 64)
    assert tool.difference(a, a + np.array([9.0, 1.0]), energy)["max"] == 1.0
    t = np.arange(1000) / 1000.0
    kept = tool.band(np.sin(2 * np.pi * 10 * t) + np.sin(2 * np.pi * 200 * t), 1000.0, 50.0)
    assert np.allclose(kept, np.sin(2 * np.pi * 10 * t), atol=1e-9)


def test_signals_have_the_asked_length_and_stay_in_range_for_sines() -> None:
    out = tool.signals(4000, 86_804.0)
    assert all(len(v) == 4000 for v in out.values())
    assert np.abs(out["sine 1000 Hz"]).max() <= 0.5
