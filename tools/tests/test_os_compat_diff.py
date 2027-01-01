"""Tests of `tools/os_compat_diff.py` on synthetic images."""

import struct

import os_compat_diff as oc
import pytest

BASE = oc.CODE_BASE


def test_strings_need_five_characters_and_a_nul():
    assert oc.strings(b"abcd\x00Soft+Treble\x00unterminated") == {"Soft+Treble"}


def test_word_diff_reports_offsets_and_pointer_words():
    old = struct.pack("<III", 1, BASE + 0x10, 7)
    new = struct.pack("<III", 1, BASE + 0x58, 9)
    diff = oc.word_diff(old, new)
    assert diff == [(4, BASE + 0x10, BASE + 0x58), (8, 7, 9)]
    assert oc.non_pointers(diff) == [8]
    with pytest.raises(ValueError):
        oc.word_diff(old, new[:4])


def test_list_entries_follow_the_object_of_the_last_call():
    code = bytearray(0x100)
    code[0x40:0x46] = b"Soft\x00\x00"
    struct.pack_into("<I", code, 0x20, BASE + 0x40)
    insns = [
        (BASE + 0x00, "mov", "r8, #2"),
        (BASE + 0x04, "bl", "#0xc0000080"),
        (BASE + 0x08, "mov", "r3, r0"),
        # literal at 0x20: 0x0c + 8 + 0x0c
        (BASE + 0x0C, "ldr", "r1, [pc, #0xc]"),
        (BASE + 0x10, "str", "r1, [r3, #8]"),
        (BASE + 0x14, "str", "r8, [r3]"),
        (BASE + 0x18, "str", "r3, [r2, #8]"),
    ]
    count, entries = oc.list_entries(insns, bytes(code), BASE + 0x04, BASE + 0x18)
    assert count == 2
    assert entries == {1: "Soft"}


def test_roms_command_compares_the_listed_slices(tmp_path, capsys, monkeypatch):
    monkeypatch.setattr(oc, "ROMS", {"t": (0, 2, 3), "short": (3, 5, 8)})
    for name, blob in (("old", b"abcx"), ("new", b"..abc")):
        (tmp_path / name).mkdir()
        (tmp_path / name / "bank0_CODE.bin").write_bytes(blob)
    assert oc.main(["roms", str(tmp_path / "old"), str(tmp_path / "new")]) == 0
    out = capsys.readouterr().out
    assert "t: 0x0 / 0x2 (3 B) identical=True" in out
    assert "short: 0x3 / 0x5 (8 B) identical=False" in out
