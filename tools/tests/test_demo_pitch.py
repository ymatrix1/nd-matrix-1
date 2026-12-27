import os
import struct
import sys

import numpy as np
import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import demo_pitch as p  # noqa: E402

RATE = 48000


def tone(freqs, seconds=2.0, rate=RATE):
    t = np.arange(int(seconds * rate)) / rate
    return sum(np.sin(2 * np.pi * f * t) for f in freqs) / len(freqs) * 0.5


def write(path, x, kind=1, bits=16, rate=RATE):
    if bits == 16:
        body = (x * 32767).astype("<i2").tobytes()
    elif bits == 24:
        body = b"".join(int(v * 8388607).to_bytes(3, "little", signed=True) for v in x)
    else:
        body = x.astype("<f4").tobytes()
    fmt = struct.pack("<HHIIHH", kind, 1, rate, rate * bits // 8, bits // 8, bits)
    chunks = b"fmt " + struct.pack("<I", 16) + fmt
    chunks += b"data" + struct.pack("<I", len(body)) + body
    path.write_bytes(b"RIFF" + struct.pack("<I", 4 + len(chunks)) + b"WAVE" + chunks)
    return path


@pytest.mark.parametrize("kind,bits", [(1, 16), (1, 24), (3, 32)])
def test_the_three_wav_formats_read_back(tmp_path, kind, bits):
    x = tone([440.0], 0.1)
    rate, y = p.read_wav_mono(write(tmp_path / "a.wav", x, kind, bits))
    assert rate == RATE
    assert np.max(np.abs(x - y)) < 1e-3


def test_a_detuned_copy_reads_as_its_offset_in_cents(tmp_path, capsys):
    notes = [220.0, 261.63, 329.63]
    ratio = 2 ** (-0.8 / 1200)
    ren = write(tmp_path / "ren.wav", tone(notes, 3.0))
    rec = write(tmp_path / "rec.wav", tone([f * ratio for f in notes], 3.0))
    cents = p.window_cents(rec, ren, (0.0, 2.5), 0.2)
    assert len(cents) == 3
    assert np.median(cents) == pytest.approx(-0.8, abs=0.1)
    assert p.main([str(rec), "--pair", f"{ren}=0:2.5"]) == 0
    assert "median -0.8" in capsys.readouterr().out


def test_a_peak_with_no_partner_is_left_out():
    assert p.match_cents([(440.0, 0.0), (500.0, -3.0)], [(440.0, 0.0)]) == [0.0]
    assert p.match_cents([(440.0, 0.0)], []) == []


def test_bad_inputs_are_refused(tmp_path):
    bad = tmp_path / "x.wav"
    bad.write_bytes(b"not a wav")
    with pytest.raises(ValueError, match="not a WAV"):
        p.read_wav_mono(bad)
    with pytest.raises(Exception, match="empty window"):
        p.parse_window("2:1")
