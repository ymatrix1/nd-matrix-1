import numpy as np
import pedal_noise_model as model
import pytest

RATE = 8000


def decaying(t, partials):
    return sum(a * 10 ** (-3 * t / d) * np.sin(2 * np.pi * f * t + p) for f, d, a, p in partials)


def test_partials_come_back_with_their_phases():
    want = [(120.0, 1.5, 0.3, 0.7), (430.0, 0.8, 0.2, -1.9)]
    x = model.synth_partials(want, RATE, RATE)
    assert np.allclose(x, decaying(np.arange(RATE) / RATE, want) * model.rise(RATE, RATE))
    assert x[0] == 0.0
    found, rest = model.fit_partials(x, RATE, 2, passes=2, ridge=1e-6)
    assert np.sum(rest**2) < 1e-3 * np.sum(x**2)
    for got, expected in zip(found, want):
        assert got == pytest.approx(expected, rel=0.05)


def test_no_partial_comes_back_up_after_the_sound():
    rng = np.random.default_rng(2)
    n = RATE // 2
    x = rng.standard_normal(n) * 10 ** (-3 * np.arange(n) / RATE / 0.5) * 0.05
    found, _ = model.fit_partials(x, RATE, 20)
    after = model.synth_partials(found, RATE, 4 * n)[2 * n :]
    assert np.abs(after).max() < np.abs(x).max()


def test_decay_time_reads_the_slope():
    t = np.arange(2 * RATE) / RATE
    x = np.sin(2 * np.pi * 200 * t) * 10 ** (-3 * t / 1.5)
    assert model.decay_time(x, RATE) == pytest.approx(1.5, rel=0.1)
    assert model.decay_time(np.ones(100), RATE) == 6.0


def test_the_noise_fit_gives_the_target_its_power_back():
    n = RATE
    levels = (0.1,) * len(model.BREAKPOINTS)
    target = model.synth_noise([(1000.0, levels)], RATE, n)
    bands = dict(model.fit_noise(target, np.zeros(n), RATE))
    made = model.synth_noise(list(bands.items()), RATE, n, seed=7)
    assert np.sqrt(np.mean(made**2)) == pytest.approx(np.sqrt(np.mean(target**2)), rel=0.25)
    assert bands[1000.0][3] == pytest.approx(0.1, rel=0.4)
    assert bands[125.0][3] < 0.01
    # Past the end it keeps falling.
    assert bands[1000.0][-1] < bands[1000.0][-3] * 0.01
    assert model.numbers([(1, 1, 1, 1)], [(1000.0, levels)]) == 4 + len(model.BREAKPOINTS)


def test_the_noise_filters_cut_the_top():
    f = np.array([1000.0, 5000.0])
    low = np.abs(model.lowpass_response(f, RATE * 4))
    assert low[0] > 0.99 and low[1] < 0.04
    band = np.abs(model.band_response(1000.0, f, RATE * 4))
    assert band[1] < 0.001 * band[0]


def test_the_high_partials_keep_their_share():
    found = [(100.0, 1.0)] * 6 + [(900.0, 1.0)] * 4
    energy = [10, 9, 8, 7, 6, 5, 1, 1, 1, 1]
    keep = model.strongest(found, energy, 5, 5)
    assert sum(found[i][0] > model.HIGH_HZ for i in keep) == int(5 * model.HIGH_SHARE)
    assert len(keep) == 5
