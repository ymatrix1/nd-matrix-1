import demo_metrics as dm
import numpy as np

RATE = 48000


def tone(freq: float, seconds: float, amp: float = 0.5) -> np.ndarray:
    t = np.arange(int(seconds * RATE)) / RATE
    x = amp * np.sin(2 * np.pi * freq * t)
    return np.stack([x, x], axis=1)


def noise(seconds: float) -> np.ndarray:
    x = np.random.default_rng(1).standard_normal(int(seconds * RATE)) * 0.1
    return np.stack([x, x], axis=1)


def test_colour_ignores_level_and_sees_a_tilt():
    x = noise(2.0)
    same = dm.colour(x, x * 0.1, RATE)
    assert same["colour"] < 0.01
    dark = np.copy(x)
    dark[1:] = 0.5 * (x[1:] + x[:-1])  # two point average: loses the top
    tilt = dm.colour(x, dark, RATE)
    assert tilt["high"] < -1.0 < tilt["high"] + 10
    assert tilt["colour"] > same["colour"]


def test_colour_of_silence_is_nan():
    assert np.isnan(dm.colour(np.zeros((RATE, 2)), noise(1.0), RATE)["colour"])


def test_trust_mask_accepts_matching_pitches_only():
    hw = np.concatenate([tone(220, 2.0), tone(440, 2.0)])
    right = hw * 0.2
    wrong = np.concatenate([tone(220, 2.0), tone(311, 2.0)])
    mask, share = dm.trust_mask(hw, [wrong], RATE)
    assert 0.3 < share < 0.7
    assert mask[: len(mask) // 3].all() and not mask[-len(mask) // 3 :].any()
    assert dm.trust_mask(hw, [wrong, right], RATE)[1] == 1.0


def test_similarity_is_zero_for_silent_frames():
    a = np.array([[1.0, 0.0], [0.0, 0.0]])
    assert dm.similarity(a, a).tolist() == [1.0, 0.0]


def test_centroid_and_width():
    assert abs(dm.centroid(tone(1000, 1.0), RATE) - 1000) < 5
    assert dm.width_db(tone(500, 1.0), RATE) == -120.0
    wide = tone(500, 1.0)
    wide[:, 1] *= -1
    assert dm.width_db(wide, RATE) > 30


def test_note_shape_reads_attack_and_decay():
    t = np.arange(2 * RATE) / RATE
    env = np.minimum(t / 0.1, 1.0) * 10 ** (-10 * np.maximum(t - 0.1, 0) / 20)
    x = np.stack([env * np.sin(2 * np.pi * 440 * t)] * 2, axis=1)
    out = dm.note_shape(x, RATE, [{"onset_s": 0.0, "offset_s": 1.5}])
    assert 70 <= out["attack_ms"] <= 100
    assert abs(out["decay_db_s"] + 10) < 1.0
    assert abs(out["bright"]) < 0.05


def test_modulation_finds_the_tremolo_rate():
    t = np.arange(3 * RATE) / RATE
    x = (1 + 0.3 * np.sin(2 * np.pi * 5 * t)) * np.sin(2 * np.pi * 440 * t)
    out = dm.modulation(np.stack([x, x], axis=1), RATE, [{"onset_s": 0.0, "offset_s": 3.0}])
    assert abs(out["mod_hz"] - 5) < 0.3
    assert out["mod_db"] > 1.0
    assert np.isnan(dm.modulation(np.zeros((RATE, 2)), RATE, [])["mod_hz"])


def test_end_decay_is_the_slope_of_the_last_release():
    held = tone(440, 1.0)
    t = np.arange(2 * RATE) / RATE
    fall = tone(440, 2.0) * (10 ** (-30 * t / 20))[:, None]
    assert abs(dm.end_decay(np.concatenate([held, fall]), RATE) + 30) < 2
    assert np.isnan(dm.end_decay(held, RATE))


def test_onset_lag_and_delay_line_up_a_late_render():
    x = np.zeros((RATE, 2))
    x[10000:20000] = tone(440, 10000 / RATE)
    late = dm.delay(x, 960, len(x))
    lag = dm.onset_lag(x, late, RATE)
    assert abs(lag + 960) <= 96
    assert np.abs(dm.delay(late, -960, len(x)) - x).max() < 1e-12


def test_measure_reports_every_family():
    x = tone(440, 2.0)
    notes = [{"onset_s": 0.0, "offset_s": 1.5}]
    mask = np.ones(100, dtype=bool)
    out = dm.measure(x, x * 0.5, RATE, notes, mask)
    assert out["d_colour"] < 0.01
    assert out["cent_ref"] == out["cent_sim"]
    assert {"attack_ms_ref", "decay_db_s_sim", "mod_hz_ref", "width_sim"} <= set(out)


def test_spectra_keep_the_energy_of_a_partial_that_is_out_of_phase():
    low, high = tone(110, 2.0)[:, 0], tone(440, 2.0)[:, 0]
    in_phase = np.stack([low + high, low + high], axis=1)
    wide = np.stack([low + high, low - high], axis=1)  # same spectrum in each channel
    assert abs(dm.centroid(wide, RATE) - dm.centroid(in_phase, RATE)) < 1
    assert dm.colour(in_phase, wide, RATE)["colour"] < 0.01
    assert dm.similarity(*(dm.semitone_frames(x, RATE) for x in (in_phase, wide))).min() > 0.999
    side_only, same = tone(440, 1.0), tone(440, 1.0)
    side_only[:, 1] *= -1  # the mix of this is silence
    assert np.allclose(dm.envelope_db(side_only, RATE), dm.envelope_db(same, RATE))
    note = [{"onset_s": 0.0, "offset_s": 1.5}]
    assert abs(dm.note_shape(wide, RATE, note)["bright"]) < 0.05


def test_width_and_colour_of_silence_are_nan():
    silent = np.zeros((RATE, 2))
    assert np.isnan(dm.width_db(silent, RATE))
    assert np.isnan(dm.width_db(noise(1.0), RATE, np.zeros(10, dtype=bool)))
    assert np.isnan(dm.colour(noise(1.0), silent, RATE)["colour"])
