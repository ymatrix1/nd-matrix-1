"""Tests for tools/library_demo_events.py on synthetic signals (no audio files, no ffmpeg)."""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import library_demo_events as lde  # noqa: E402

R = 8000


def tone(seconds: float, hz: float, amp: float = 1.0) -> np.ndarray:
    t = np.arange(int(seconds * R)) / R
    return np.repeat((amp * np.sin(2 * np.pi * hz * t))[:, None], 2, axis=1)


def test_manifest_hashes_the_named_files(tmp_path: Path) -> None:
    (tmp_path / "A_demo.mp3").write_bytes(b"abc")
    row = lde.manifest(["https://x.test/m/A%20demo.mp3"], tmp_path)[0]
    assert row == f"https://x.test/m/A%20demo.mp3,3,{hashlib.sha256(b'abc').hexdigest()}"


def test_keyoff_reads_the_drop_after_a_release() -> None:
    x = tone(2.0, 440)
    x[R:] *= 0.1
    assert lde.keyoff(x, 1.0, rate=R) == pytest.approx(-20, abs=0.5)


def test_clear_onsets_skip_those_next_to_a_release() -> None:
    events = [{"onset_s": t, "offset_s": o} for t, o in ((0.0, 1.0), (1.1, 3.0), (2.0, 4.0))]
    assert lde.clear_onsets(events, until_s=10) == [0.0, 2.0]
    assert lde.clear_onsets(events, until_s=1.0) == [0.0]


def test_colour_is_relative_to_the_middle_octaves() -> None:
    bands = lde.colour(tone(1.0, 504), [0.1, 0.5], rate=R)
    assert int(np.argmax(bands)) == lde.OCTAVES.index(504)


def test_levels_are_relative_to_the_first_window() -> None:
    x = tone(2.0, 440)
    x[R:] *= 0.5
    assert lde.levels(x, 0.0, 1.0, 2, rate=R) == pytest.approx([0, -6.02], abs=0.1)


def test_scan_finds_a_quiet_thud_before_the_first_note() -> None:
    x = np.random.default_rng(1).standard_normal((3 * R, 2)) * 1e-5
    x[R // 2 : R // 2 + R // 5] += tone(0.2, 90, 0.01)
    x[R * 3 // 2 :] += tone(1.5, 440, 0.5)
    found = lde.scan(x, rate=R)
    assert found and found[0]["where"] == "pre"
    assert found[0]["time_s"] == pytest.approx(0.5, abs=0.05)
    assert found[0]["under_db"] < -20


def test_press_compares_peaks_with_the_chord() -> None:
    chord, pedal = tone(4.0, 200), tone(4.0, 90, 0.1)
    assert lde.press(pedal, chord, rate=R) == pytest.approx((-20, -20), abs=0.2)


def test_main_prints_numbers(monkeypatch, capsys) -> None:
    monkeypatch.setattr(lde, "load", lambda path: np.ones((3 * lde.RATE, 2)))
    assert lde.main(["levels", "x.wav", "0", "0.5", "3"]) == 0
    assert capsys.readouterr().out.split() == ["+0", "+0", "+0"]
