import numpy as np
import pedal_noise_fit as fit
import pytest

RATE = 8000


def test_wav_round_trip_and_rejects_other_files(tmp_path):
    x = np.sin(np.arange(800) / 10) * 0.5
    path = str(tmp_path / "a.wav")
    fit.write_wav(path, RATE, x)
    rate, y = fit.read_wav(path)
    assert rate == RATE and y.shape == (800, 1)
    assert np.abs(x - y[:, 0]).max() < 1e-3
    split = fit.mid_side(np.array([[1.0, 0.0], [0.5, 0.5]]))
    assert split["mid"].tolist() == [0.5, 0.5] and split["side"].tolist() == [0.5, 0.0]
    assert fit.mid_side(y)["side"].max() == 0.0
    bad = tmp_path / "b.wav"
    bad.write_bytes(b"not a wav file at all")
    with pytest.raises(ValueError):
        fit.read_wav(str(bad))


def test_repeated_plays_line_up_and_average():
    rng = np.random.default_rng(3)
    x = rng.standard_normal(2000)
    late = np.concatenate([np.zeros(5), x[:-5]])
    assert fit.align(x, late, 10) == 5
    out = fit.average([{"mid": x}, {"mid": late * 2}], RATE)["mid"]
    assert np.corrcoef(out[100:1900], x[100:1900])[0, 1] > 0.99


def test_equalise_applies_the_gain():
    t = np.arange(RATE) / RATE
    x = np.sin(2 * np.pi * 200 * t)
    y = fit.equalise(x, RATE, np.full(len(fit.model.BAND_CENTRES), -6.0))
    assert np.abs(y[500:-500]).max() == pytest.approx(0.501, rel=0.02)


def test_the_targets_take_the_direct_tone_for_the_hard_press():
    n = 290 * RATE
    t = np.arange(n) / RATE
    demo = np.sin(2 * np.pi * 200 * t)[:, None] * [1.0, 0.8]
    direct = demo * 0.5
    assert fit.quiet_gain(demo, direct, RATE) == pytest.approx(-6.0, abs=0.3)
    assert fit.hard_tone(demo, direct, RATE)["mid"][
        fit.model.BAND_CENTRES.index(198.4)
    ] == pytest.approx(-6.0, abs=0.3)
    every = fit.targets(demo, direct, RATE)
    assert tuple(every) == fit.EVENTS
    for event in ("hard", "soft"):
        assert np.abs(every[event]["mid"]).max() == pytest.approx(0.45, rel=0.1)


def test_onset_resample_and_the_command_line():
    x = np.zeros(RATE)
    x[4000:] = 1.0
    assert fit.onset(x) == 4000
    assert len(fit.resample(x, RATE, 4000)) == 4000
    with pytest.raises(SystemExit):
        fit.main([])


def test_real_plays_keep_or_equalise_the_demo():
    t = np.arange(290 * RATE) / RATE
    demo = np.sin(2 * np.pi * 200 * t)[:, None] * [1.0, 0.8]
    direct = demo * 0.5
    for equalised in (False, True):
        play = fit.real_play(demo, direct, RATE, ("demo", 261.262, 0.5), equalised)
        assert np.abs(play[:, 0]).max() == pytest.approx(0.5, rel=0.1)
    assert fit.real_play(demo, direct, RATE, ("direct", 100.0, 0.5)).shape == (4000, 2)
    # The firm press has a single clean take, so none is held out for it.
    assert set(fit.HELD) == set(fit.PAIRS) == set(fit.EVENTS) - {"firm"}


def test_the_rust_table_carries_the_numbers_and_a_test():
    sound = ([(78.4, 3.0, 0.25, -1.5)], [(992.1, (0.001,) * 7)])
    text = fit.rust_table({("hard", "mid"): sound, ("hard", "side"): sound})
    assert "const HARD_MID: Sound" in text and "const HARD_SIDE: Sound" in text
    assert "(78.400, 3.0000, 0.250000, -1.5000)," in text
    assert "(992.1, [0.0010000, " in text
    assert "const BREAKPOINTS: [f32; 7]" in text
    assert "for sound in [HARD_MID, HARD_SIDE]" in text and "#[test]" in text


def test_splice_keeps_the_head_and_carries_on_with_the_lined_up_tail():
    x = np.random.default_rng(4).standard_normal(RATE)
    head = {"mid": x[: RATE // 2], "side": x[: RATE // 2]}
    late = np.concatenate([np.zeros(7), x[:-7]])
    out = fit.splice(head, {"mid": late, "side": late}, RATE)["mid"]
    assert len(out) == RATE
    assert np.abs(out[: RATE // 4] - x[: RATE // 4]).max() < 1e-9
    assert np.corrcoef(out[RATE // 2 : -100], x[RATE // 2 : -100])[0, 1] > 0.99


def test_a_single_decaying_take_is_not_moved():
    t = np.arange(2000) / RATE
    x = np.exp(-t * 60) * np.sin(2 * np.pi * 500 * t)
    out = fit.average([{"mid": x}], RATE)["mid"]
    assert np.abs(out - x).max() < 1e-12
