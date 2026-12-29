import struct

import numpy as np
import pytest
import synth_unison_pan_lle as t


def wav(samples: np.ndarray, rate: int) -> bytes:
    body = samples.astype("<f4").tobytes()
    fmt = struct.pack("<HHIIHH", 3, 2, rate, rate * 8, 8, 32)
    chunks = b"fmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", len(body)) + body
    return b"RIFF" + struct.pack("<I", 4 + len(chunks)) + b"WAVE" + chunks


def test_partner_ratios_find_each_voice_and_its_strong_channel():
    rate, f0 = 24_000, 2000.0
    time = np.arange(rate) / rate
    below = np.sin(2 * np.pi * f0 * 2 ** (-2 / 1200) * time)
    above = np.sin(2 * np.pi * f0 * 2 ** (2 / 1200) * time)
    stereo = np.stack([0.4 * below + above, below + 0.4 * above], axis=1)
    x, got_rate = t.read_wav(wav(stereo, rate))
    assert got_rate == rate and x.shape == (rate, 2)
    rows = t.partner_ratios(x, rate, f0, (1,))
    assert [(r[1], r[2]) for r in rows] == [("below", "right"), ("above", "left")]
    assert all(r[3] == pytest.approx(0.4, abs=0.01) for r in rows)


def test_edit_makes_a_dry_unison_patch():
    program = {"synth": {"layer_a": {}, "fx_a": {"reverb_enabled": True, "amp_type": 3}}}
    wave = next(c for c in t.CASES if c[0] == "wave_0_0")
    out = t.edit(program, wave)
    assert out["synth"]["layer_a"]["osc_mode"] == "Wavetable"
    assert out["synth"]["layer_a"]["unison"] == 1
    assert out["synth"]["fx_a"] == {"reverb_enabled": False, "amp_type": 3}
    assert t.note_hz(69) == 440.0
