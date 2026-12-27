import importlib.util

import numpy as np
import pedal_noise_fit as fit
import pedal_noise_refine as refine
import testskip


def table():
    partials = [(100.5, 0.5, 0.2, 1.0), (400.0, 0.25, 0.05, -2.0)]
    bands = [(198.4, (0.01, 0.01, 0.008, 0.005, 0.002, 0.0001, 0.0000001))]
    return {("hard", "mid"): (partials, bands)}


def test_reads_back_the_printed_table_also_after_rustfmt_wraps_it():
    printed = fit.rust_table(table())
    got = refine.read_table(printed)["hard", "mid"]
    assert got[0] == table()["hard", "mid"][0]
    assert got[1][0][0] == 198.4 and len(got[1][0][1]) == 7
    wrapped = printed.replace("(198.4, [", "(\n            198.4,\n            [").replace(
        "]),\n    ],\n};", "],\n        ),\n    ],\n};"
    )
    assert refine.read_table(wrapped)["hard", "mid"][1] == got[1]


def test_weight_templates_and_decimation():
    weight = refine.heard(np.array([30.0, 500.0, 2000.0]))
    assert weight[1] > weight[0] > 0 and weight[2] > 0
    noise = refine.band_templates([198.4], 11025.0, length=1 << 14)
    assert abs(np.sqrt(np.mean(noise**2)) - 1.0) < 0.25
    t = np.arange(4000) / refine.RATE
    low = refine.decimate(np.sin(2 * np.pi * 441 * t))
    assert len(low) == 1000 and abs(np.abs(low).max() - 1.0) < 0.05


def test_refine_brings_a_wrong_sound_closer():
    if importlib.util.find_spec("torch") is None:
        testskip.skip("torch is not installed (uv run --with torch)")
    n = refine.RATE // 4
    t = np.arange(n) / refine.RATE
    target = 0.2 * 10 ** (-3 * t / 0.3) * np.sin(2 * np.pi * 200 * t)
    bands = [(198.4, (1e-7,) * 7)]
    partials, _ = refine.refine(target, [(200.0, 0.3, 0.05, 0.0)], bands, steps=150)
    assert abs(partials[0][2] - 0.2) < abs(0.05 - 0.2) / 2
