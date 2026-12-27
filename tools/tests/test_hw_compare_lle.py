"""Tests for tools/hw_compare_lle.py and the LLE half of tools/hw_compare.py (synthetic files)."""

from __future__ import annotations

import subprocess
import sys
import zipfile
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import hw_compare as hc  # noqa: E402
import hw_compare_core as core  # noqa: E402
import hw_compare_lle as lle  # noqa: E402

SEG = {
    "id": "s",
    "entry": "Program/Bank A/X.ns4p",
    "duration_s": 1.0,
    "notes": [{"midi": 60, "onset_s": 0.0, "offset_s": 0.5}],
    "pedal": [{"t": 0.25, "value": 127}],
    "lle": {"library": "Piano/P.npno", "sample": "Samp/S.nsmp4"},
}


@pytest.fixture
def backup(tmp_path):
    path = tmp_path / "bank.ns4b"
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("Program/Bank A/X.ns4p", (bytes(range(256)) * 4)[:868])
        z.writestr("Piano/P.npno", b"piano")
        z.writestr("Samp/S.nsmp4", b"sample")
    return path


@pytest.fixture
def images(tmp_path):
    d = tmp_path / "img"
    (d / "arm").mkdir(parents=True)
    (d / "arm" / "bank0_CODE.bin").write_bytes(b"code")
    (d / "arm" / "eeprom.bin").write_bytes(b"someone else's program")
    return d


def test_program_dir_boots_the_segment_program_and_leaves_the_source(tmp_path, backup, images):
    dest = lle.program_dir(images, backup, SEG["entry"], tmp_path / "seg")
    assert (dest / "arm" / "bank0_CODE.bin").read_bytes() == b"code"
    eeprom = (dest / "arm" / "eeprom.bin").read_bytes()
    assert len(eeprom) == 0x40000 and b"X" in eeprom
    assert (images / "arm" / "eeprom.bin").read_bytes() == b"someone else's program"


def test_sound_args_pass_the_piano_to_the_arm_and_the_sample_dsp(tmp_path, backup):
    flags, env = lle.sound_args(backup, SEG, tmp_path / "snd")
    npno = str(tmp_path / "snd" / "P.npno")
    assert flags == ["--library", npno, "--npno", npno, "--sample", str(tmp_path / "snd/S.nsmp4")]
    assert env == {"NS4_LLE_IIR_ACCEL": "1"}
    assert Path(npno).read_bytes() == b"piano"
    assert lle.sound_args(backup, {**SEG, "lle": {}}, tmp_path / "snd") == ([], {})


def test_an_unknown_sound_key_is_an_error():
    with pytest.raises(ValueError, match="unknown lle keys"):
        lle.check_sounds({**SEG, "lle": {"libary": "x"}})


def test_lead_shifts_notes_and_pedal_together():
    args = core.lle_note_args(SEG, 100, lead_s=0.5)
    assert args == [
        "--note-on",
        "12000:60:100",
        "--note-off",
        "24000:60",
        "--cc",
        "18000:64:127",
    ]
    assert [core.pedal_cc(v) for v in (0, 31, 32, 95, 96, 127)] == [0, 0, 64, 64, 127, 127]


def test_render_lle_boots_the_program_trims_the_lead_and_rerenders_on_new_flags(
    tmp_path, backup, images, monkeypatch
):
    calls = []
    rate = core.LLE_FRAME_RATE_HZ
    lead = round(lle.LEAD_S * rate)

    def fake_run(cmd, check=True, env=None):
        calls.append((list(cmd), env))
        x = np.zeros((lead + 4096, 2))
        x[lead:] = 0.25  # only what follows the lead is audible
        core.write_wav_f32(Path(cmd[cmd.index("--wav") + 1]), x, int(rate))
        return subprocess.CompletedProcess(cmd, 0, "log", "")

    monkeypatch.setattr(hc, "run", fake_run)
    monkeypatch.setattr(hc, "exe", lambda name: Path(name))
    args = SimpleNamespace(backup=backup, lle_dir=images, lle_run="run", lle_tail_s=0.0)
    work = tmp_path / "work"
    work.mkdir()
    out = hc.render_lle(args, SEG, work)
    _, y = core.read_wav(out)
    assert y[100, 0] == pytest.approx(0.25, abs=1e-3)
    cmd, env = calls[0]
    assert cmd[cmd.index("--dir") + 1] == work / "lle_img"
    assert cmd[cmd.index("--ticks") + 1] == 36000
    assert {"--keep-boot-ports", "--library", "--npno", "--sample"} <= set(cmd)
    assert env == {"NS4_LLE_IIR_ACCEL": "1"}
    hc.render_lle(args, SEG, work)
    assert len(calls) == 1, "unchanged command reuses lle.wav"
    hc.render_lle(args, {**SEG, "lle": {}}, work)
    assert len(calls) == 2, "another command renders again"


def test_run_adds_to_the_environment():
    code = "import os; print(os.environ['NS4_X'], 'PATH' in os.environ)"
    assert hc.run([sys.executable, "-c", code], env={"NS4_X": "1"}).stdout.split() == ["1", "True"]
