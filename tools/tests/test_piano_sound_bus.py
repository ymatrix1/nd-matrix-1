"""Tests of `tools/piano_sound_bus.py` on synthetic captures."""

import argparse
import json
import sys
import zipfile
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import piano_sound_bus as psb  # noqa: E402

RATE = psb.smp_bus_levels.FRAME_RATE


def capture(x: np.ndarray) -> bytes:
    return np.repeat(x.astype("<f4"), 2).tobytes()


def noise(frames: int = 13_000) -> np.ndarray:
    return np.random.default_rng(7).standard_normal(frames) * 0.1


def test_fit_recovers_the_delay_and_the_gain():
    x = noise()
    late = np.concatenate([np.zeros(60), 0.5 * x])
    got = psb.fit(capture(late), capture(x))
    assert got["lag"] == 60
    for gain, correlation in got["windows"]:
        assert gain == pytest.approx(-6.0206, abs=1e-3)
        assert correlation == pytest.approx(1.0, abs=1e-6)


def test_a_silent_or_short_window_has_no_figure():
    x = noise(int(0.02 * RATE))
    got = psb.fit(capture(x), capture(x))
    assert got["windows"][0][0] == pytest.approx(0.0)
    assert got["windows"][1:] == [(None, None), (None, None)]
    quiet = psb.fit(capture(np.zeros(13_000)), capture(noise()))
    assert quiet["windows"] == [(None, None)] * 3


def test_sounds_reads_the_class_byte_of_each_piano(tmp_path):
    path = tmp_path / "b.ns4b"
    body = bytearray(0x50)
    body[psb.CLASS_BYTE] = 7
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("Piano/Clavinet/H.npno", bytes(body))
        z.writestr("Sample/x.nsmp4", b"")
    assert psb.sounds(path) == [("Piano/Clavinet/H.npno", 7)]


@pytest.mark.parametrize("member", ["Piano/...npno", "Piano/x/...npno"])
def test_a_member_name_that_leaves_the_output_folder_is_refused(tmp_path, member):
    path = tmp_path / "b.ns4b"
    with zipfile.ZipFile(path, "w") as z:
        z.writestr(member, bytes(0x50))
    with pytest.raises(ValueError, match="unsafe"):
        psb.sounds(path)
    assert psb.work_name("Piano/Grand/A B.npno") == "A_B"


def test_two_members_that_would_share_a_work_folder_are_refused(tmp_path):
    path = tmp_path / "b.ns4b"
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("Piano/Grand/Foo Bar.npno", bytes(0x50))
        z.writestr("Piano/Upright/Foo_Bar.npno", bytes(0x50))
    with pytest.raises(ValueError, match="share"):
        psb.sounds(path)


def test_census_counts_only_programs_whose_piano_plays_in_a_scene(tmp_path, capsys):
    def row(entry, scene_1, scene_2, a=None, b=None):
        return {
            "entry": entry,
            "routing": {"exact_masks": [scene_1, scene_2]},
            "sounds": {"piano_a_class": a, "piano_b_class": b},
        }

    rows = [
        row("grand", 0b0100, 0, a=5),
        row("harpsi in scene II", 0b0001, 0b1000, a=4, b=7),
        row("piano section off", 0b0001, 0, a=5),
        row("sound not loaded", 0b0100, 0),
    ]
    path = tmp_path / "sweep.jsonl"
    path.write_text("".join(json.dumps(r) + "\n" for r in rows))
    assert psb.main(["--ns4b", "unused", "--census", str(path)]) == 0
    assert json.loads(capsys.readouterr().out) == {
        "programs": 4,
        "with_piano": 2,
        "two_voice": 1,
        "harpsichord": ["harpsi in scene II"],
    }


def test_the_sweep_needs_its_inputs(tmp_path):
    with pytest.raises(SystemExit):
        psb.main(["--ns4b", str(tmp_path / "b")])


def test_lle_key_follows_the_program_the_images_and_the_capture_scripts(tmp_path, monkeypatch):
    names = ["live", "smp", "eeprom", "ns4b", "bank0_CODE.bin", "bank0_SRAM.bin"]
    for name in names:
        (tmp_path / name).write_bytes(name.encode())
    args = argparse.Namespace(
        note=60,
        fw_dir=tmp_path,
        **{n: tmp_path / n for n in ("live", "smp", "eeprom", "ns4b")},
    )
    key = psb.lle_key(args, b"p")
    assert psb.lle_key(args, b"p") == key
    assert psb.lle_key(args, b"q") != key
    (tmp_path / "smp").write_bytes(b"other image")
    assert psb.lle_key(args, b"p") != key
    scripts = tmp_path / "scripts"
    scripts.mkdir()
    (scripts / "arm_dsp_live.py").write_text("velocity = 100")
    monkeypatch.setattr(psb.plb, "TOOLS", scripts)
    key = psb.lle_key(args, b"p")
    (scripts / "arm_dsp_live.py").write_text("velocity = 90")
    assert psb.lle_key(args, b"p") != key


def test_a_silent_capture_fails_and_is_not_cached(tmp_path):
    rate = psb.smp_bus_levels.FRAME_RATE
    frames = int(psb.WINDOWS[-1][1] * rate) + psb.MAX_LAG
    tone = np.sin(np.arange(frames) * 0.1).astype("<f4").repeat(2).tobytes()
    done = tmp_path / "lle.key"
    done.write_text("old")
    for lle, native in ((bytes(len(tone)), tone), (tone, bytes(len(tone))), (tone[:800], tone)):
        got = psb.measured({"sound": "s"}, lle, native, done, "new")
        assert got == {"sound": "s", "error": "a capture is silent or too short"}
        assert not done.exists()
    got = psb.measured({"sound": "s"}, tone, tone, done, "new")
    assert "error" not in got and done.read_text() == "new"


def test_summary_groups_by_class_and_lists_failures():
    rows = [
        {"sound": "a", "class": 5, "lag": 0, "windows": [(-8.0, 1.0), (-8.0, 1.0), (None, None)]},
        {"sound": "b", "class": 5, "lag": 0, "windows": [(-6.0, 1.0), (-6.0, 1.0), (None, None)]},
        {"sound": "c", "class": 7, "error": "no voice"},
    ]
    text = "\n".join(psb.summary(rows))
    assert "class  5 n= 2: -7.00 (-8.00..-6.00) | -7.00 (-8.00..-6.00) | --" in text
    assert "FAILED c: no voice" in text
    assert "class  7 n=" not in text
