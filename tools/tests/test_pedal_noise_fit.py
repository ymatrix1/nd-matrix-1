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


def test_matrix_pencil_recovers_decaying_partials():
    partials = [(78.4, 3.0, 0.3), (130.0, 1.0, 0.2)]
    y = fit.synth_partials(partials, 2000, 3000)
    found = sorted(fit.matrix_pencil(y, 2000, 4), key=lambda p: -p[2])[:2]
    for (hz, t60, _), (want_hz, want_t60, _) in zip(sorted(found), partials):
        assert hz == pytest.approx(want_hz, abs=0.1)
        assert t60 == pytest.approx(want_t60, rel=0.05)


def test_the_level_fit_recovers_partial_and_noise_levels():
    n = 2 * RATE
    target = fit.synth_partials([(400.0, 1.5, 0.3)], RATE, n)
    target += fit.synth_noise([(1000.0, 0.05, 4.0)], RATE, n)
    floor = np.full(750, 1e-12)
    partials, bands = fit.fit_model(
        target,
        RATE,
        [(400.0, 1.5), (600.0, 1.5)],
        [(1000.0, 4.0), (2000.0, 4.0)],
        floor,
        count=1,
        bands=1,
        steps=100,
    )
    assert partials[0][:2] == (400.0, 1.5)
    assert partials[0][2] == pytest.approx(0.3, rel=0.1)
    assert bands[0][0] == 1000.0 and bands[0][2] == 4.0
    assert bands[0][1] == pytest.approx(0.05, rel=0.2)


def test_bands_envelope_and_error():
    t = np.arange(2 * RATE) / RATE
    x = np.sin(2 * np.pi * 1000 * t)
    powers = fit.band_powers(x, RATE)
    assert fit.THIRD_OCTAVES[int(np.argmax(powers))] == 1000.0
    assert powers.max() == pytest.approx(0.5, rel=0.05)
    assert fit.envelope(x, RATE, (0.0, 1.0, 9.0)) == pytest.approx([-3.0, -3.0], abs=0.1)
    floor = np.zeros(len(fit.THIRD_OCTAVES))
    assert fit.table_error(x, x, RATE, floor) == pytest.approx(0.0, abs=1e-6)
    assert fit.table_error(x, x / 2, RATE, floor) == pytest.approx(6.0, abs=0.3)


def test_onset_decimate_and_resample():
    x = np.zeros(RATE)
    x[4000:] = 1.0
    assert fit.onset(x) == 4000
    t = np.arange(RATE) / RATE
    low = fit.decimate(np.sin(2 * np.pi * 50 * t), 4)
    assert len(low) == RATE // 4
    assert np.abs(low[200:-200]).max() == pytest.approx(1.0, abs=0.01)
    assert len(fit.resample(np.sin(2 * np.pi * 50 * t), RATE, 4000)) == 4000
    assert fit.windows(0.52) == [(0.0, 0.3), (0.3, 0.52)]
    assert fit.windows(2.15)[-1] == (1.0, 2.0)


def test_the_rust_table_carries_the_numbers_and_a_test():
    sound = ([(78.4, 3.0, 0.25)], [(1000.0, 0.001, 0.4)], 0.02)
    text = fit.rust_table({("hard", "mid"): sound, ("hard", "side"): sound})
    assert "const HARD_MID: Sound" in text and "const HARD_SIDE: Sound" in text
    assert "rise_s: 0.020," in text
    assert "(78.40, 3.000, 0.250000)," in text
    assert "(1000.0, 0.0010000, 0.400)," in text
    assert "for sound in [HARD_MID, HARD_SIDE]" in text and "#[test]" in text


def test_width_and_the_command_line():
    mid = np.ones(10)
    assert fit.width_db({"mid": mid, "side": mid / 10}) == pytest.approx(-20.0)
    with pytest.raises(SystemExit):
        fit.main([])


def test_the_rise_time_follows_the_onset():
    t = np.arange(RATE) / RATE
    x = np.sin(2 * np.pi * 400 * t)
    assert fit.rise_time(x, RATE) == pytest.approx(0.01)
    slow = x * fit.attack(RATE, RATE, 0.08)
    assert 0.05 <= fit.rise_time(slow, RATE) <= 0.09
    assert fit.attack(4, 1000, 0.0).tolist() == [1.0] * 4
