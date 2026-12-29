import json
import shutil
import sys

import lle_census_audio as au
import numpy as np
import pytest
import score_pairs as sp


def make_pair(root, name, extra=None, audio=b"audio"):
    d = root / name
    d.mkdir(parents=True)
    (d / "p.ns4p").write_bytes(name.encode())
    (d / "hw.wav").write_bytes(audio)
    (d / "n.json").write_text(json.dumps([{"midi": 60, "onset_s": 0.0, "offset_s": 0.5}]))
    spec = {"program": "p.ns4p", "audio": "hw.wav", "events": "n.json"} | (extra or {})
    (d / f"{name}.pair.json").write_text(json.dumps(spec))


def test_discover_gives_content_ids_without_names(tmp_path):
    make_pair(tmp_path, "forum-somebody")
    make_pair(tmp_path, "other", audio=b"b")
    pairs = sp.discover(tmp_path)
    assert len(pairs) == 2 and all(p["id"].startswith("hw-") for p in pairs)
    assert pairs == sorted(pairs, key=lambda p: p["id"])
    assert not any("forum" in p["id"] for p in pairs)


def test_discover_names_the_missing_field_or_file(tmp_path):
    make_pair(tmp_path, "a", {"lle": "nope.wav"})
    with pytest.raises(ValueError, match="lle"):
        sp.discover(tmp_path)
    (tmp_path / "a" / "a.pair.json").write_text("{}")
    with pytest.raises(ValueError, match="program"):
        sp.discover(tmp_path)


def test_onsets_align_a_late_or_early_recording():
    core = np.zeros((100, 2))
    core[10:] = 1.0
    late = np.concatenate([np.zeros((5, 2)), core])
    assert sp.onset(sp.align(late, core, None)) == 10
    assert sp.onset(sp.align(core[8:], core, None)) == 10
    assert sp.onset(sp.align(late, core, 5 / sp.RATE)) == 10
    assert sp.onset(np.zeros((4, 2))) == 0


def test_windows_follow_the_notes_and_a_given_window_has_no_tail():
    held, tail = sp.windows({}, (0.0, 1.0), sp.RATE * 4)
    assert held == (1440, 48000) and tail == (48960, 48960 + 72000)
    assert sp.windows({}, (0.0, 1.0), 49000)[1] is None
    assert sp.windows({"window_s": [0.5, 1.0]}, (0.0, 1.0), sp.RATE * 4) == ((24000, 48000), None)
    assert sp.note_span('{"events": [{"onset_s": 1, "offset_s": 2}]}') == (1, 2)


def test_render_command_uses_the_pair_backup_and_flags(tmp_path):
    pair = {"program": "p", "events": "e", "flags": ["--x"], "backup": "mine"}
    cmd = sp.render_command("ns4", pair, "factory", tmp_path / "o.wav", 1.0)
    assert cmd[3:7] == ["--backup", "mine", "--program-file", "p"]
    assert cmd[-1] == "--x" and "48000" in cmd
    assert "--backup" not in sp.render_command("ns4", {"program": "p", "events": "e"}, None, "o", 1)


@pytest.mark.skipif(not shutil.which("ffmpeg"), reason="ffmpeg is not installed")
def test_a_pair_whose_recording_is_the_render_scores_zero(tmp_path, monkeypatch):
    make_pair(tmp_path / "pairs", "a")
    pair = sp.discover(tmp_path / "pairs")[0]
    t = np.arange(sp.RATE) / sp.RATE
    x = (0.5 * np.sin(2 * np.pi * 440 * t) * (t < 0.5)).astype("<f4")
    frames = np.stack([x, x], axis=1)
    write = (
        "import sys,struct,numpy as np\n"
        "d=open(sys.argv[1],'rb').read()\n"
        "open(sys.argv[-1],'wb').write(b'RIFF'+struct.pack('<I',36+len(d))+b'WAVEfmt '"
        "+struct.pack('<IHHIIHH',16,3,2,48000,384000,8,32)+b'data'+struct.pack('<I',len(d))+d)\n"
    )
    (tmp_path / "raw").write_bytes(frames.tobytes())
    fake = tmp_path / "ns4"
    script = tmp_path / "fake.py"
    script.write_text(write)
    real_run = sp.subprocess.run

    def run_fake(cmd, **kwargs):
        # a Python stand-in for the `ns4` binary, started without a shell (Windows)
        if cmd[0] == str(fake):
            cmd = [sys.executable, str(script), str(tmp_path / "raw"), cmd[-1]]
        return real_run(cmd, **kwargs)

    monkeypatch.setattr(sp.subprocess, "run", run_fake)
    sp.subprocess.run([str(fake), str(tmp_path / "hw.wav")], check=True)
    shutil.copy(tmp_path / "hw.wav", pair["audio"])
    assert len(au.read_wav(tmp_path / "hw.wav")) == sp.RATE
    rows = sp.run([pair], fake, None, tmp_path / "work", 2)
    assert rows[0]["status"] == "ok", rows
    assert rows[0]["gaps"]["colour"] == pytest.approx(0.0, abs=0.01)
    assert rows[0]["gaps"]["level"] == pytest.approx(0.0, abs=0.01)
    assert rows[0]["gaps"]["width"] is None, "a mono recording has no width to score"
    failed = sp.run([pair], tmp_path / "absent", None, tmp_path / "work", 1)
    assert failed[0]["status"] == "failed"


def test_pairs_that_differ_only_in_flags_or_windows_get_their_own_id(tmp_path):
    # Same program, audio and events: a shared id would make them share one render.
    make_pair(tmp_path, "plain")
    make_pair(tmp_path, "pedal", {"flags": ["--cc", "11:127@0"]})
    make_pair(tmp_path, "late", {"start_s": 0.5})
    make_pair(tmp_path, "short", {"window_s": [0.0, 0.2]})
    assert len({p["id"] for p in sp.discover(tmp_path)}) == 4
