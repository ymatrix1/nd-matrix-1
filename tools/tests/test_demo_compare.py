import argparse
import csv
import json
import struct
from pathlib import Path

import demo_compare as dc
import numpy as np

RATE = dc.RATE


def write_wav(path: Path, x: np.ndarray, rate: int = RATE) -> None:
    data = x.astype("<f4").tobytes()
    fmt = struct.pack("<HHIIHH", 3, 2, rate, rate * 8, 8, 32)
    body = b"WAVEfmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", len(data)) + data
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


def tone(midi: float, seconds: float) -> np.ndarray:
    t = np.arange(int(seconds * RATE)) / RATE
    x = 0.3 * np.sin(2 * np.pi * 440 * 2 ** ((midi - 69) / 12) * t)
    return np.stack([x, x], axis=1)


def demo(tmp_path: Path, **extra) -> dict:
    write_wav(tmp_path / "hw.wav", tone(60, 3.0))
    notes = {"events": [{"midi": 60, "onset_s": 0.5, "offset_s": 2.5, "velocity": 3}]}
    (tmp_path / "n.json").write_text(json.dumps(notes))
    return {
        "program": "P",
        "passage": [0.5, 2.0],
        "wav": str(tmp_path / "hw.wav"),
        "notes": str(tmp_path / "n.json"),
        "offset": 12,
    } | extra


def test_passage_uses_keys_and_one_velocity(tmp_path):
    out = dc.passage(demo(tmp_path))
    assert out["events"] == [{"midi": 48, "onset_s": 0.0, "offset_s": 1.5, "velocity": 90}]


def test_passage_lengths_and_ticks(tmp_path):
    d = demo(tmp_path)
    assert dc.frames_of(d) == int(2.5 * RATE)
    assert len(dc.hw_passage(d)) == dc.frames_of(d)
    assert dc.lle_ticks(d) == dc.LEAD_TICKS + 60000
    d["second_piano"] = "b.npno"
    assert dc.lle_extra(d, {}) == ("--ticks", "61500", "--library-second", "b.npno")


def test_load_wav_resamples_the_lle_rate(tmp_path):
    write_wav(tmp_path / "a.wav", np.zeros((43402, 2)), 43402)
    assert abs(len(dc.load_wav(tmp_path / "a.wav")) - RATE) < 3


def test_render_command_carries_flags_and_backup():
    cmd = dc.render_command(Path("ns4"), Path("b.ns4b"), "E", Path("e.json"), 9, ["--x"], Path("o"))
    assert cmd[:5] == ["ns4", "render-patch", "E", "--backup", "b.ns4b"]
    assert cmd[-3:] == ["--x", "--wav", "o"]


def test_best_offset_picks_the_octave_that_matches(tmp_path):
    hw = dc.hw_passage(demo(tmp_path))

    def render(d: dict) -> np.ndarray:
        return tone(dc.passage(d)["events"][0]["midi"] + 12, 2.5)

    offset, score = dc.best_offset(demo(tmp_path), render, hw)
    assert offset == 12
    assert score > 0.9


def test_pitch_sim_of_a_silent_reference_is_nan():
    assert np.isnan(dc.pitch_sim(np.zeros((RATE, 2)), tone(60, 1.0)))


def test_compare_demo_rows_cover_both_references(tmp_path):
    d = demo(tmp_path)
    x = dc.hw_passage(d)
    lead = np.zeros((int(dc.LEAD_TICKS / dc.TICK_RATE * RATE), 2))
    rows = dc.compare_demo(d, {"default": x * 0.5}, np.concatenate([lead, x]), None)
    assert [(r["sim"], r["ref"]) for r in rows] == [
        ("default", "recording"),
        ("lle", "recording"),
        ("default", "lle"),
    ]
    assert rows[0]["trusted"] == 1.0
    assert rows[0]["pitch_sim"] > 0.99
    assert rows[0]["d_colour"] < 0.1


def test_mixed_program_compares_the_lle_only_with_the_muted_core(tmp_path):
    assert dc.mixed({"engines": ["piano", "synth"], "piano_bus_tap": True})
    # the default oracle carries the piano, so the whole render is compared (D1768)
    assert not dc.mixed({"engines": ["piano", "synth"]})
    assert not dc.mixed({"engines": ["piano"]})
    assert not dc.mixed({"engines": ["synth"]})
    d = demo(tmp_path)
    x = dc.hw_passage(d)
    lead = np.zeros((int(dc.LEAD_TICKS / dc.TICK_RATE * RATE), 2))
    padded = np.concatenate([lead, x])
    rows = dc.compare_demo(d, {"default": x}, padded, padded)
    assert [(r["sim"], r["ref"]) for r in rows] == [
        ("default", "recording"),
        ("default-np", "lle"),
    ]
    assert rows[1]["d_colour"] < 0.1  # the muted render shares the oracle's lead-in


def test_write_csv_rounds_and_unions_fields(tmp_path):
    dc.write_csv([{"a": 1.2345}, {"b": "x"}], tmp_path / "out" / "r.csv")
    rows = list(csv.DictReader((tmp_path / "out" / "r.csv").open()))
    assert rows == [{"a": "1.23", "b": ""}, {"a": "", "b": "x"}]


def test_tail_row_renders_the_whole_demo(tmp_path, monkeypatch):
    d = demo(tmp_path)

    def fake_run(cmd, **_):
        write_wav(Path(cmd[cmd.index("--wav") + 1]), tone(60, 5.0))

    monkeypatch.setattr(dc.subprocess, "run", fake_run)
    ns = argparse.Namespace(work=tmp_path, bin=Path("bin"), backup=Path("b"))
    row = dc.tail_row(d, ns, {"slug": "s", "entry": "E"})
    assert row["program"] == "P"
    assert np.isnan(row["end_decay_ref"])


def fake_core(monkeypatch):
    def run(cmd, **_):
        events = json.loads(Path(cmd[cmd.index("--events") + 1]).read_text())["events"]
        seconds = int(cmd[cmd.index("--frames") + 1]) / RATE
        write_wav(Path(cmd[cmd.index("--wav") + 1]), tone(events[0]["midi"] + 12, seconds))

    monkeypatch.setattr(dc.subprocess, "run", run)


def test_tail_row_searches_an_auto_offset(tmp_path, monkeypatch):
    fake_core(monkeypatch)
    ns = argparse.Namespace(work=tmp_path, bin=Path("bin"), backup=Path("b"))
    row = dc.tail_row(demo(tmp_path, offset="auto"), ns, {"slug": "s", "entry": "E"})
    assert row["program"] == "P"


def test_velocity_rows_share_one_mask(tmp_path, monkeypatch):
    fake_core(monkeypatch)
    ns = argparse.Namespace(work=tmp_path, bin=Path("bin"), backup=Path("b"))
    rows = dc.velocity_rows(demo(tmp_path), ns, {"slug": "s", "entry": "E"}, [60, 120])
    assert [r["velocity"] for r in rows] == [60, 120]
    assert rows[0]["trusted"] == rows[1]["trusted"] == 1.0


def test_render_note_holds_one_key_through_every_variant(tmp_path, monkeypatch):
    fake_core(monkeypatch)
    ns = argparse.Namespace(work=tmp_path, bin=Path("bin"), backup=Path("b"), lle_dir=None)
    d = demo(tmp_path, variants={"x": ["--x"]})
    out = dc.render_note(d, ns, {"slug": "s", "entry": "E"}, 48)
    events = json.loads((out / "notes.json").read_text())["events"]
    assert [(e["midi"], e["offset_s"]) for e in events] == [(48, 2.9)]
    assert sorted(p.name for p in (out / "core" / "s").glob("*.wav")) == ["default.wav", "x.wav"]
