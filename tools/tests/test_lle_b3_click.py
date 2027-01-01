"""`lle_b3_click` on synthetic signals: no render, LLE or firmware needed."""

from __future__ import annotations

import struct

import lle_b3_click as click
import numpy as np
import pytest

RATE = 48_000
ON, OFF = 2400, 24_000  # ticks of 24 kHz: 0.1 s and 1 s


def note(burst: float) -> np.ndarray:
    """A held 440 Hz sine from 0.1 s to 1 s with a 2 kHz burst of amplitude `burst` at key-down."""
    t = np.arange(int(1.2 * RATE)) / RATE
    x = np.where((t >= 0.1) & (t < 1.0), np.sin(2 * np.pi * 440 * t), 0.0)
    hit = (t >= 0.1) & (t < 0.11)
    return x + np.where(hit, burst * np.sin(2 * np.pi * 2000 * t), 0.0)


def wav(path, x: np.ndarray):
    data = x.astype("<f4").tobytes()
    fmt = struct.pack("<HHIIHH", 3, 1, RATE, RATE * 4, 4, 32)
    chunks = b"fmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", len(data)) + data
    path.write_bytes(b"RIFF" + struct.pack("<I", 4 + len(chunks)) + b"WAVE" + chunks)
    return path


def test_a_louder_burst_reads_higher_in_its_band():
    quiet = click.transient(note(0.01), RATE, ON, OFF)
    loud = click.transient(note(1.0), RATE, ON, OFF)
    assert loud[0] - quiet[0] > 20.0
    assert abs(loud[0] - 0.0) < 4.0  # a burst as loud as the note reads near 0 dB


def test_silence_is_an_error():
    with pytest.raises(ValueError, match="silent"):
        click.transient(np.zeros(2 * RATE), RATE, ON, OFF)


def test_the_criterion_needs_every_band_closer():
    lle = [-30.0] * 6
    assert click.step_is_closer(lle, [0.0] * 6, [-25.0] * 6)
    assert not click.step_is_closer(lle, [0.0] * 6, [-25.0] * 5 + [10.0])


def test_main_exits_one_when_the_step_is_no_closer(tmp_path, capsys):
    lle = wav(tmp_path / "lle.wav", note(0.01))
    near = wav(tmp_path / "near.wav", note(0.02))
    far = wav(tmp_path / "far.wav", note(1.0))
    args = ["--on", str(ON), "--off", str(OFF), "--lle", str(lle)]
    assert click.main([*args, "--burst", str(far), "--step", str(far)]) == 1
    assert "FAIL" in capsys.readouterr().out
    assert click.load(near, ON, OFF)[0] < click.load(far, ON, OFF)[0]
