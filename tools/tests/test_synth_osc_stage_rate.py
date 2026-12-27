"""Synthetic signals only: no firmware, no vendor audio."""

from __future__ import annotations

import struct

import numpy as np
import synth_osc_stage_rate as mod

RATE = 43_402


def tone(*parts: tuple[float, float]) -> tuple[np.ndarray, np.ndarray]:
    t = np.arange(RATE // 4) / RATE
    return mod.spectrum(sum(a * np.sin(2 * np.pi * f * t) for f, a in parts), RATE)


def test_the_band_share_and_the_harmonics_of_two_tones():
    f, s = tone((1000.0, 1.0), (12_000.0, 0.5))
    assert abs(mod.band_share_db(f, s) - 10 * np.log10(0.25 / 1.25)) < 0.1
    assert abs(mod.harmonic_db(f, s, 1000.0, 1)) < 0.1
    assert abs(mod.harmonic_db(f, s, 1000.0, 12) - 20 * np.log10(0.5)) < 0.1


def test_power_off_the_series_is_the_alias_share():
    f, s = tone((1000.0, 1.0), (2000.0, 0.5))
    assert mod.off_series_db(f, s, 1000.0) < -50
    f, s = tone((1000.0, 1.0), (2500.0, 0.1), (400.0, 0.1))
    assert abs(mod.off_series_db(f, s, 1000.0) - 10 * np.log10(0.02 / 1.02)) < 0.2


def test_bare_edits_layer_a_only_and_keeps_the_input():
    program = {"synth": {"layer_a": {"filter_on": True, "level": 0.5}, "layer_b": {"x": 1}}}
    out = mod.bare(program, "square", 1)
    a = out["synth"]["layer_a"]
    assert (a["waveform"], a["osc_wave"], a["octave"], a["filter_on"]) == ("Pulse", 3, 1, False)
    assert a["level"] == 0.5 and out["synth"]["layer_b"] == {"x": 1}
    assert program["synth"]["layer_a"]["filter_on"] is True


def test_the_harness_wav_is_read_as_the_mean_of_both_channels(tmp_path):
    body = struct.pack("<4f", 1.0, 0.0, 0.5, 0.5)
    head = b"RIFF" + bytes(4) + b"WAVEfmt " + struct.pack("<IHHI", 16, 3, 2, RATE)
    path = tmp_path / "x.wav"
    path.write_bytes(head + bytes(44 - len(head)) + body)
    x, rate = mod.read_wav(path)
    assert rate == RATE and list(x) == [0.5, 0.5]
    assert list(mod.cut(x, 2.0, 0.5, 1.0)) == [0.5]


def test_the_two_commands_parse():
    ns = mod.parser().parse_args(["air", "--default", "a", "--switch", "b", "--out", "c"])
    assert ns.cmd == "air" and str(ns.switch) == "b"
    assert mod.SWITCH == "--synth-osc-stage-rate"
