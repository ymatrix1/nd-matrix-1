"""Tests for tools/lle_piano_check.py (synthetic tones only)."""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import hw_compare_core as core  # noqa: E402
import lle_piano_check as chk  # noqa: E402


def tone(path, hz, gain, rate, partials=(1.0, 0.8, 0.5)):
    t = np.arange(int(rate * 1.5)) / rate
    x = sum(a * np.sin(2 * np.pi * hz * (k + 1) * t) for k, a in enumerate(partials))
    core.write_wav_f32(path, gain * x, rate)


@pytest.mark.parametrize("key", [28, 60, 96])
def test_fundamental_of_a_rich_tone_is_found(tmp_path, key):
    hz = 440 * 2 ** ((key - 69) / 12) * 2 ** (7 / 1200)
    tone(tmp_path / "a.wav", hz, 0.1, 43402)
    cents, _ = chk.measure(tmp_path / "a.wav", key, 0.2, 1.2)
    assert cents == pytest.approx(7.0, abs=0.5)


def test_an_octave_error_is_reported_as_one(tmp_path):
    tone(tmp_path / "a.wav", 523.25, 0.1, 48000)
    cents, _ = chk.measure(tmp_path / "a.wav", 60, 0.2, 1.2)
    assert cents == pytest.approx(1200.0, abs=1.0)


def test_compare_reads_each_rate_and_reports_level_and_silence(tmp_path, capsys):
    lle, nat = tmp_path / "lle", tmp_path / "nat"
    lle.mkdir(), nat.mkdir()
    for name, hz in (("n60", 261.63), ("v20", 261.63)):
        tone(lle / f"{name}.wav", hz, 0.05, 43402)
        tone(nat / f"{name}.wav", hz, 0.1, 48000)
    core.write_wav_f32(lle / "n72.wav", np.zeros(48000 * 2), 43402)
    tone(nat / "n72.wav", 523.25, 0.1, 48000)
    tone(lle / "other.wav", 100, 0.1, 48000)
    rows = chk.compare(lle, nat, 0.2, 1.2)
    assert [r["name"] for r in rows] == ["n60", "n72", "v20"]
    assert rows[0]["cents"] == pytest.approx(0.0, abs=0.5)
    assert rows[0]["level_db"] == pytest.approx(0.0, abs=0.05)
    assert rows[1]["cents"] is None
    assert chk.main(["--lle", str(lle), "--native", str(nat), "--from", "0.2"]) == 0
    assert "| n72 | silent |" in capsys.readouterr().out


def test_the_lle_host_is_read_in_dac_terms(tmp_path):
    lle, nat = tmp_path / "lle", tmp_path / "nat"
    lle.mkdir(), nat.mkdir()
    tone(lle / "n60.wav", 261.63, 0.05, 43402)
    tone(nat / "n60.wav", 261.63, 0.1, 48000)
    assert chk.HOST_TO_DAC_DB == pytest.approx(6.0206, abs=1e-4)
    raw = chk.compare(lle, nat, 0.2, 1.2, 0.0)
    assert raw[0]["level_db"] == pytest.approx(-6.02, abs=0.05)
    assert chk.compare(lle, nat, 0.2, 1.2)[0]["level_db"] == pytest.approx(0.0, abs=0.05)


def test_no_matching_files_is_an_error(tmp_path):
    with pytest.raises(SystemExit, match="no matching"):
        chk.main(["--lle", str(tmp_path), "--native", str(tmp_path)])
