"""`sample_vel_programs`: band levels and the summary, on synthetic signals."""

import io
import struct
import sys
import zipfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import sample_vel_programs as p  # noqa: E402


def wav(path: Path, mono: np.ndarray, rate: int = 48_000) -> None:
    pcm = np.repeat(mono.astype("<f4"), 2).tobytes()
    fmt = struct.pack("<HHIIHH", 3, 2, rate, rate * 8, 8, 32)
    body = b"WAVEfmt " + struct.pack("<I", len(fmt)) + fmt
    body += b"data" + struct.pack("<I", len(pcm)) + pcm
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


def test_band_levels_and_the_move_between_two_velocities(tmp_path):
    t = np.arange(24_000) / 48_000
    dull = np.sin(2 * np.pi * 200 * t) + 0.01 * np.sin(2 * np.pi * 6000 * t)
    bright = np.sin(2 * np.pi * 200 * t) + 0.1 * np.sin(2 * np.pi * 6000 * t)
    levels = []
    for name, signal in (("soft", dull), ("hard", bright)):
        wav(tmp_path / name, signal)
        rate, mono = p.read_wav(tmp_path / name)
        levels.append(p.band_levels(rate, mono, 0.0))
    move = p.moves(*levels)
    assert abs(move["4.5-18k"] + 20) < 0.5
    assert p.band_levels(48_000, np.zeros(24_000), 0.0) is None
    assert p.moves(None, levels[1])["4.5-18k"] is None


def test_summary_counts_programs_closer_and_farther():
    def row(off, on, lle):
        return {w: {"b": v} for w, v in (("off", off), ("on", on), ("lle", lle))}

    got = p.summarise([row(0, -9, -10), row(0, -5, 0), row(None, 0, 0)], "b")
    assert got["programs"] == 2
    assert got["closer by 1 dB"] == 1 and got["farther by 1 dB"] == 1
    assert p.summarise([], "b") == {"programs": 0}


def test_programs_are_selected_by_mode_and_labelled_by_bank_and_slot():
    layers = [
        {"program": "A:11 Program", "layer": 0, "entry": "x"},
        {"program": "A:12 Program", "layer": 0, "entry": "y"},
    ]
    assert list(p.selected(layers, {"x": 1, "y": 6}.get)) == ["A:11 Program"]
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as z:
        z.writestr("Program/Bank B/N.ns4p", bytes(12) + struct.pack("<HH", 1, 9))
    with zipfile.ZipFile(data) as z:
        assert p.labels(z) == {"B:22 Program": "Program/Bank B/N.ns4p"}
