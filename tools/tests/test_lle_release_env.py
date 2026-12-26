"""Unit tests for tools/lle_release_env.py (synthetic signals)."""

from __future__ import annotations

import json
import struct

import lle_census_audio as au
import lle_full_census as fc
import lle_release_env as re_
import numpy as np
import pytest

FRAMES = au.frame_of_tick(fc.TICKS)
OFF = au.frame_of_tick(fc.NOTE_OFF)


def render(tail: float) -> np.ndarray:
    """A tone that falls to `tail` times its held amplitude at the note off."""
    t = np.arange(FRAMES) / au.RATE
    x = 0.1 * np.sin(2 * np.pi * 1000.0 * t)
    x[OFF:] *= tail
    return np.stack([x, x], axis=1)


def write_wav(path, x: np.ndarray) -> None:
    data = x.astype("<f4").tobytes()
    head = struct.pack("<HHIIHH", 3, 2, round(au.RATE), round(au.RATE) * 8, 8, 32)
    body = b"WAVE" + b"fmt " + struct.pack("<I", 16) + head
    body += b"data" + struct.pack("<I", len(data)) + data
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


def test_windows_are_relative_to_the_held_level() -> None:
    levels = re_.windows(render(0.1), 3)
    assert levels == pytest.approx([-20.0, -20.0, -20.0], abs=0.2)
    assert re_.windows(render(0.0), 1) == [-99.0]


def test_windows_refuse_a_silent_note() -> None:
    with pytest.raises(ValueError):
        re_.windows(np.zeros((FRAMES, 2)), 1)


def test_report_gives_the_gap_of_each_label(tmp_path) -> None:
    work, quiet = tmp_path / "work", tmp_path / "quiet"
    (work / "lle").mkdir(parents=True)
    (quiet / "native").mkdir(parents=True)
    row = {"slug": "p", "engines": ["organ"], "fx": "org:rvb", "master_compressor": 0}
    (work / "index.jsonl").write_text(json.dumps(row) + "\n")
    write_wav(work / "lle" / "p.dry.wav", render(0.1))
    (work / "lle" / "p.dry.json").write_text('{"rc": 0}')
    write_wav(quiet / "native" / "p.dry.wav", render(0.0))
    out = re_.report(work, [("off", quiet)], 2)
    assert out[0] == "p"
    assert out[-1] == "off: tail gap median -60.0 dB over 1 programs, 0 within 10 dB"


def test_report_leaves_silent_notes_out_of_the_median(tmp_path) -> None:
    work, mute = tmp_path / "work", tmp_path / "mute"
    (work / "lle").mkdir(parents=True)
    (mute / "native").mkdir(parents=True)
    row = {"slug": "p", "engines": ["organ"], "fx": "org:rvb", "master_compressor": 0}
    (work / "index.jsonl").write_text(json.dumps(row) + "\n")
    write_wav(work / "lle" / "p.dry.wav", np.zeros((FRAMES, 2)))
    (work / "lle" / "p.dry.json").write_text('{"rc": 0}')
    write_wav(mute / "native" / "p.dry.wav", np.zeros((FRAMES, 2)))
    out = re_.report(work, [("off", mute)], 2)
    assert out[-1] == "off: no tail gap, 1 silent left out"


def test_labelled_needs_both_parts() -> None:
    assert re_.labelled("a=b")[0] == "a"
    with pytest.raises(re_.argparse.ArgumentTypeError):
        re_.labelled("a")
