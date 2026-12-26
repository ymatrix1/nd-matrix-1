import struct

import numpy as np
import pytest
import wav_pitch_offset as wpo

LLE_RATE = 43402
NATIVE_RATE = 48000


def tone(rate, hz, secs=0.5):
    t = np.arange(int(rate * secs)) / rate
    return sum(np.sin(2 * np.pi * hz * k * t) / k for k in range(1, 9))


def write_wav(path, rate, x):
    data = np.asarray(x, np.float32).tobytes()
    fmt = struct.pack("<HHIIHH", 3, 1, rate, rate * 4, 4, 32)
    body = b"WAVEfmt " + struct.pack("<I", 16) + fmt
    body += b"data" + struct.pack("<I", len(data)) + data
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


def test_the_same_pitch_at_two_rates_has_no_offset():
    semitones, corr = wpo.offset(
        tone(NATIVE_RATE, 261.63), NATIVE_RATE, tone(LLE_RATE, 261.63), LLE_RATE
    )
    assert abs(semitones) <= wpo.STEP
    assert corr > 0.95


def test_reading_the_lle_rate_as_48_khz_is_1_74_semitones_sharp():
    semitones, _ = wpo.offset(
        tone(NATIVE_RATE, 261.63), NATIVE_RATE, tone(LLE_RATE, 261.63), NATIVE_RATE
    )
    assert abs(semitones - 1.74) <= wpo.STEP


def test_silence_is_refused():
    with pytest.raises(ValueError, match="silent"):
        wpo.offset(np.zeros(1000), NATIVE_RATE, tone(LLE_RATE, 100.0), LLE_RATE)


def test_main_reads_each_header_rate(tmp_path, capsys):
    a, b = tmp_path / "a.wav", tmp_path / "b.wav"
    write_wav(a, NATIVE_RATE, tone(NATIVE_RATE, 220.0))
    write_wav(b, LLE_RATE, tone(LLE_RATE, 220.0 * 2 ** (2 / 12)))
    assert wpo.main([str(a), str(b)]) == 0
    out = capsys.readouterr().out
    assert out.startswith(("+1.95", "+2.00", "+2.05"))
    assert f"rates {NATIVE_RATE} {LLE_RATE}" in out
