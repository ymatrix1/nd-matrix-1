"""Unit tests of the firmware vibrato probe (synthetic data only)."""

import re
import struct
from pathlib import Path

import arm_vibrato as vib
import numpy as np


def test_depth_parameter_floors():
    assert [vib.depth_parameter(127, a) for a in (0, 5, 10, 25, 50)] == [0, 12, 25, 63, 127]
    assert vib.depth_parameter(32, 25) == 16


def test_fade_times():
    for d, seconds in ((1, 0.174), (8, 0.375), (16, 0.620), (30, 0.850)):
        assert abs(vib.fade_seconds(d) - seconds) < 1e-3


def test_start_word_gives_the_delay():
    for d in (1, 8, 30):
        passes = -(vib.start_word(d) + 2**25) / vib.step_word(d)
        assert abs(passes / vib.PASS_HZ - 0.1 * d) < 1e-9


def test_law_errors_are_zero_for_its_own_words():
    start = [(round(vib.start_word(d)) if d else 0) & 0xFFFFFFFF for d in range(31)]
    step = [round(vib.step_word(d)) if d else 0 for d in range(31)]
    assert max(vib.law_errors(start, step)) < 1e-3


def test_words_are_read_little_endian_at_the_address():
    image = bytes(8) + struct.pack("<2I", 1, 0xFFFFFFFF)
    assert vib.words_at(image, vib.CODE_BASE + 8, 2) == [1, 0xFFFFFFFF]


def test_patch_sets_only_the_named_bits():
    data = vib.patch(bytes(700), mode=2, amount=50)
    bits = int.from_bytes(data, "big")
    assert bits >> (5600 - 3320 - 3) & 7 == 2
    assert bits >> (5600 - 4820 - 6) & 63 == 50
    assert bin(bits).count("1") == 4


def test_fit_finds_rate_and_depth():
    rate = 16_000
    t = np.arange(2 * rate) / rate
    pitch = 440 * 2 ** (50 * np.sin(2 * np.pi * 4.95 * t) / 1200)
    tone = np.sin(2 * np.pi * np.cumsum(pitch) / rate)
    hz, peak = vib.fit_vibrato(tone, rate, 440.0)
    assert abs(hz - 4.95) < 0.02
    assert abs(peak - 50) < 0.5


def test_the_rust_fade_is_the_fit_that_law_checks_against_the_image():
    # `arm_vibrato.py law` compares `fade_seconds` with the ARM's words; the Rust cubic is the same.
    source = (
        Path(__file__).resolve().parents[2] / "crates/nord-core/src/synth/fw_vibrato.rs"
    ).read_text(encoding="utf-8")
    body = re.search(r"const FADE: \[f32; 4\] = \[(.*?)\];", source).group(1)
    c = [float(x.replace("_", "")) for x in body.split(",")]
    for d in range(1, 31):
        assert abs(c[0] + d * (c[1] + d * (c[2] + d * c[3])) - vib.fade_seconds(d)) < 1e-6
