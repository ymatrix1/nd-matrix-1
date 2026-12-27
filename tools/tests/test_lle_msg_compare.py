"""Tests for tools/lle_msg_compare.py (synthetic messages only)."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import lle_msg_compare as cmp  # noqa: E402


def dump(d: Path, msgs):
    d.mkdir()
    (d / "pno1.msgs").write_text("".join(f"--msg {p}:{w:#x}={v:#x}\n" for p, w, v in msgs))
    return d


def test_periodic_writes_are_removed_from_run_and_capture(tmp_path, capsys):
    tick = [(5, 0x10, 1), (105, 0x10, 1)]
    keys = [(50, 0x20, 2), (50, 0x21, 3), (50, 0x22, 4)]
    run = dump(tmp_path / "run", [*tick, *keys, (90, 0x20, 0)])
    idle = dump(tmp_path / "idle", tick)
    script = tmp_path / "cap.script"
    script.write_text("# note\n0 0x10 1\n1 0x20 2\n1 0x21 9  # other value\n1 0x30 4\nbad\n")
    r = cmp.compare(
        cmp.read_dump(run / "pno1.msgs"),
        cmp.read_dump(idle / "pno1.msgs"),
        cmp.read_script(script),
    )
    assert r == {
        "run_down": 3,
        "run_later": 1,
        "capture": 4,
        "same_word_and_value": 1,
        "capture_left_periodic": 1,
        "capture_left_other": 2,
        "words_only_in_run": 1,
        "words_only_in_capture": 1,
    }
    argv = ["--run", str(run), "--idle", str(idle), "--capture", str(script)]
    assert cmp.main(argv) == 0
    assert "run_down: 3" in capsys.readouterr().out


def test_a_key_that_adds_nothing_is_an_error():
    with pytest.raises(ValueError, match="adds no message"):
        cmp.compare([(1, 1, 1)], [(1, 1, 1)], [])
