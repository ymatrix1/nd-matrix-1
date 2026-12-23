import numpy as np
import reverb_tail_bands as tb


def test_send_and_dry_words_are_equal_power_and_end_fully_wet():
    assert tb.send(127) == 1.0 and tb.dry(127) == 0.0
    assert abs(tb.send(38) - 0.15010) < 1e-5 and abs(tb.dry(38) - 0.98867) < 1e-5


def test_direct_path_is_recovered_from_three_renders():
    rng = np.random.default_rng(1)
    bus, wet, d = (rng.standard_normal((64, 2)) for _ in range(3))
    renders = (tb.dry(v) * bus + tb.send(v) * wet + d for v in (0, 38, 127))
    assert np.allclose(tb.direct_path(*renders), d)


def test_wav_round_trip_keeps_the_samples(tmp_path):
    header = b"RIFF\0\0\0\0WAVEfmt \x04\0\0\0abcddata\0\0\0\0"
    (tmp_path / "like.wav").write_bytes(header)
    x = np.array([[0.5, -0.25], [1.0, 0.0]])
    tb.write_wav(tmp_path / "x.wav", x, tmp_path / "like.wav")
    assert np.array_equal(tb.read_wav(tmp_path / "x.wav"), x)


def test_t60_of_an_exponential_and_band_split():
    t = np.arange(int(6 * tb.RATE)) / tb.RATE
    env = 10 ** (-3 * t / 4.0)  # 60 dB in 4 s
    tone = env * np.sin(2 * np.pi * 500 * t)
    x = np.stack([tone, tone], axis=1)
    assert abs(tb.t60(x, 0.0, 6.0) - 4.0) < 0.05
    assert tb.level_db(tb.band(x, 354, 707), 0.0, 1.0) > tb.level_db(tb.band(x, 1414, 2828), 0, 1)
    assert tb.t60(x, 0.0, 1.0) is None


def test_rows_report_every_band_with_zero_difference_for_equal_signals():
    t = np.arange(int(12.5 * tb.RATE)) / tb.RATE
    tone = 10 ** (-3 * t / 8.0) * np.sin(2 * np.pi * 500 * t)
    x = np.stack([tone, tone], axis=1)
    out = tb.rows(8, x, x)
    assert len(out) == len(tb.BANDS)
    broad = out[0].split(",")
    assert broad[:2] == ["8", "broad"] and broad[2] == broad[3] and broad[5] == "+0.0"
