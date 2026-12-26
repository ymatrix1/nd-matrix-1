"""Tests of `arp_note_search` on synthesised arpeggios built in memory."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import arp_note_search as ans
import numpy as np
import pytest
from hw_compare_core import write_wav_f32

SR = 48_000
STEP = 60 / 128 / 4


def tone(midi: int, seconds: float, sub: bool = False) -> np.ndarray:
    """A short square blip, optionally with a square one octave below."""
    t = np.arange(int(seconds * SR)) / SR
    f = 440.0 * 2 ** ((midi - 69) / 12)
    x = np.sign(np.sin(2 * np.pi * f * t))
    if sub:
        x = 0.4 * x + np.sign(np.sin(np.pi * f * t))
    return 0.2 * x * np.minimum(t / 0.004, 1.0) * np.exp(-t / 0.05)


def arpeggio(notes: list[int], start_s: float = 0.0, sub: bool = False) -> np.ndarray:
    """One blip per step."""
    out = np.zeros(int((start_s + (len(notes) + 1) * STEP) * SR))
    for k, midi in enumerate(notes):
        a = int((start_s + k * STEP) * SR)
        blip = tone(midi, 0.8 * STEP, sub)
        out[a : a + len(blip)] += blip
    return out


def up_down(keys: tuple[int, ...]) -> list[int]:
    """Up/down walk over the keys and their octave, as long as the longest test needs."""
    pool = sorted([*keys, *(k + 12 for k in keys)])
    walk = pool + pool[-2:0:-1]
    return (walk * 20)[:40]


@pytest.mark.parametrize("start_s", [0.0, 0.031, 0.09])
def test_the_step_grid_is_found(start_s: float) -> None:
    x = arpeggio([60, 64, 62, 69] * 5, start_s)
    phase = ans.step_phase(x, SR, STEP)
    assert abs((phase - start_s + STEP / 2) % STEP - STEP / 2) < 0.012


def test_step_pitches_reads_the_notes_and_the_sub_octave() -> None:
    notes = [64, 61, 70, 66, 73, 62] * 3  # arbitrary
    assert ans.step_pitches(arpeggio(notes, 0.04), SR, STEP, 18) == notes
    low = ans.step_pitches(arpeggio(notes, 0.04, sub=True), SR, STEP, 18)
    assert low == [n - 12 for n in notes]


def test_a_silent_step_has_no_pitch() -> None:
    assert ans.step_pitch(np.zeros(4096), SR) is None


def test_match_finds_the_offset_and_folds_the_octave() -> None:
    rec = [50, 54, None, 57]
    share, offset = ans.match(rec, [45, 45, 50, 54, 99, 57, 45])
    assert (share, offset) == (1.0, 2)
    assert ans.match(rec, [62, 66, 0, 69])[0] == 0.0
    assert ans.match(rec, [62, 66, 0, 69], fold=True)[0] == 1.0


def test_key_sets_counts_every_set_once() -> None:
    sets = list(ans.key_sets(89, 93, 2))
    assert len(sets) == 5 + 10
    assert list(ans.key_sets(89, 93, 2, 2)) == sets[5:]
    assert ans.events((89, 93), 2.0)["events"][1] == {"midi": 93, "onset_s": 0.0, "offset_s": 2.0}


def test_search_ranks_the_held_keys_first() -> None:
    rec = ans.step_pitches(arpeggio(up_down((62, 65))[3:], 0.02), SR, STEP, 18)

    def render(keys: tuple[int, ...]) -> tuple[int, np.ndarray]:
        return SR, arpeggio(up_down(keys)[:30])

    rows = ans.search(rec, ans.key_sets(60, 69, 2), render, STEP, 30, jobs=2)
    assert rows[0]["keys"] == [62, 65]
    assert rows[0]["exact"] == 1.0 > rows[1]["exact"]
    assert "[62, 65]" in ans.format_row(rows[0])


def test_the_lle_command_holds_every_key() -> None:
    cmd = ans.lle_command(Path("lle"), Path("img"), (60, 67), 1.0, Path("o.wav"))
    assert cmd[cmd.index("--ticks") + 1] == str(ans.LLE_NOTE_TICK + 24_000)
    notes = [c for c in cmd if c.startswith(f"{ans.LLE_NOTE_TICK}:")]
    assert notes == ["1500:60:100", "1500:67:100"]
    assert "--master-clock" in cmd


def test_confirm_needs_the_image_directory() -> None:
    args = ["p.ns4p", "r.wav", "--step-s", "0.1", "--lo", "89", "--hi", "90", "--confirm", "1"]
    with pytest.raises(SystemExit):
        ans.main(args)


def fake_run(calls: list[list[str]]):
    """Stands in for `ns4 render-patch` and `lle_engine_run`: writes the arpeggio of the keys."""

    def run(cmd: list[str], **_: object) -> subprocess.CompletedProcess:
        calls.append(cmd)
        wav = Path(cmd[cmd.index("--wav") + 1])
        if "--events" in cmd:
            ev = json.loads(Path(cmd[cmd.index("--events") + 1]).read_text())
            keys = tuple(e["midi"] for e in ev["events"])
            x = arpeggio(up_down(keys)[:30])
        else:
            keys = tuple(int(c.split(":")[1]) for c in cmd if c.startswith(f"{ans.LLE_NOTE_TICK}:"))
            boot = np.zeros(int(ans.LLE_NOTE_TICK / ans.TICK_RATE * SR))
            x = np.concatenate([boot, arpeggio(up_down(keys)[:30])])
        write_wav_f32(wav, np.stack([x, x], axis=1), SR)
        return subprocess.CompletedProcess(cmd, 0, "", "")

    return run


def test_the_renderers_return_mono_from_the_note(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[list[str]] = []
    monkeypatch.setattr(ans.subprocess, "run", fake_run(calls))
    monkeypatch.setattr(ans, "image_dir", lambda lle_dir, out, program: out)
    want = arpeggio(up_down((62, 65))[:30])
    for render in (
        ans.ns4_renderer(Path("ns4"), Path("p.ns4p"), 4.0),
        ans.lle_renderer(Path("lle"), Path("images"), Path("p.ns4p"), 4.0),
    ):
        rate, x = render((62, 65))
        assert rate == SR
        np.testing.assert_allclose(x, want, atol=1e-6)
    assert calls[0][1] == "render-patch"
    assert calls[1][0] == "lle"


def test_main_prints_the_held_keys_and_confirms_them(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    calls: list[list[str]] = []
    monkeypatch.setattr(ans.subprocess, "run", fake_run(calls))
    monkeypatch.setattr(ans, "image_dir", lambda lle_dir, out, program: out)
    rec = tmp_path / "rec.wav"
    write_wav_f32(rec, arpeggio(up_down((62, 65))[:30]), SR)
    out = tmp_path / "rows.json"
    args = ["p.ns4p", str(rec), "--step-s", str(STEP), "--lo", "60", "--hi", "66"]
    args += ["--max-keys", "2", "--steps", "18", "--period", "6", "--out", str(out)]
    args += ["--confirm", "1", "--lle-dir", str(tmp_path), "--top", "1"]
    assert ans.main(args) == 0
    printed = capsys.readouterr().out.splitlines()
    assert printed[1].endswith("[62, 65]") and printed[-1].endswith("[62, 65]")
    assert printed[-2] == "LLE"
    assert json.loads(out.read_text())["rows"][0]["keys"] == [62, 65]


def test_a_failed_render_reports_what_the_renderer_said(monkeypatch: pytest.MonkeyPatch) -> None:
    def run(cmd: list[str], **_: object) -> subprocess.CompletedProcess:
        return subprocess.CompletedProcess(cmd, 1, "", "error: bad program\n")

    monkeypatch.setattr(ans.subprocess, "run", run)
    monkeypatch.setattr(ans, "image_dir", lambda lle_dir, out, program: out)
    for render in (
        ans.ns4_renderer(Path("ns4"), Path("p.ns4p"), 1.0),
        ans.lle_renderer(Path("lle"), Path("images"), Path("p.ns4p"), 1.0),
    ):
        with pytest.raises(RuntimeError, match="exited with 1: error: bad program"):
            render((60,))


def test_a_window_without_a_pitch_renders_nothing(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    calls: list[list[str]] = []
    monkeypatch.setattr(ans.subprocess, "run", fake_run(calls))
    rec = tmp_path / "silent.wav"
    write_wav_f32(rec, np.zeros((2 * SR, 2)), SR)
    args = ["p.ns4p", str(rec), "--step-s", str(STEP), "--lo", "60", "--hi", "66"]
    args += ["--confirm", "1", "--lle-dir", str(tmp_path)]
    with pytest.raises(SystemExit):
        ans.main(args)
    assert "readable pitch" in capsys.readouterr().err
    assert calls == []
