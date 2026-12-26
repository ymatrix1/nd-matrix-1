"""Tests for the synth voice output stage check (synthetic words only)."""

from __future__ import annotations

import struct
import subprocess

import pytest
import synth_voice_stage as svs


def word(value: float) -> int:
    return int.from_bytes(struct.pack(">f", value), "big")


def line(addr: int, words: list[int]) -> str:
    body = " ".join(f"{w:08x}" for w in words)
    return f"probe pno2:{addr:#x}+8: peak 1.0, first non-zero tick 0, last [{body}]"


def test_parse_probes_reads_address_and_words():
    text = "noise\n" + line(0xC10B6, [1, 2, 3]) + "\nprobe org1:0x10+8: last [00000004]\n"
    assert svs.parse_probes(text) == {0xC10B6: [1, 2, 3]}


def test_table_scale_follows_the_index_bit():
    assert svs.table_scale(22 | 10 << 6) == 512
    assert svs.table_scale(0x5F) == 1


def test_table_index_floors_towards_minus_infinity():
    assert svs.table_index(1.5 / 512, 512) == (1, 0.5)
    assert svs.table_index(-0.25, 1) == (-1, 0.75)


def test_stage_output_puts_the_gain_before_the_table():
    # a table that clips at 4 entries: the gain decides whether the sample reaches the clip
    def entry(i: int) -> float:
        return max(-4, min(4, i)) / 512

    x = 8 / 512
    assert svs.stage_output([x], 1.0, 1.0, 1.0, 1.0, 1.0, 512, entry) == [4 / 512]
    assert svs.stage_output([x], 0.25, 1.0, 1.0, 1.0, 1.0, 512, entry) == [2 / 512]
    # post and level scale the table output, drive and pre scale its input
    assert svs.stage_output([x], 0.25, 2.0, 0.5, 3.0, 2.0, 512, entry) == [12 / 512]


def test_window_starts_cover_each_index_and_its_successor():
    assert svs.window_starts([0, 3, 7, 40]) == [0, 8, 40]
    for i in (0, 3, 7, 40):
        for j in (i, i + 1):
            assert any(s <= j < s + svs.PROBE_WORDS for s in svs.window_starts([0, 3, 7, 40]))


def fake_runner(memory: dict[int, float | int]):
    def run(cmd, **_kwargs):
        out = []
        for flag, spec in zip(cmd, cmd[1:], strict=False):
            if flag == "--probe":
                addr = int(spec.split(":")[1], 16)
                out.append(line(addr, [_word(memory.get(addr + i, 0.0)) for i in range(8)]))
        return subprocess.CompletedProcess(cmd, 0, "\n".join(out), "")

    def _word(value):
        return value if isinstance(value, int) else word(value)

    return run


def test_check_recomputes_the_slot_from_the_probed_words(monkeypatch):
    centre = 0xB02E8
    memory: dict[int, float | int] = {
        svs.GAIN: 0.5,
        svs.PRE: 1.0,
        svs.DRIVE: 1.0,
        svs.DRIVE + 2: 2.0,
        svs.TABLE: centre,
        svs.SHIFT: 22 | 10 << 6,
        svs.POST_A: 1.0,
        svs.POST_B: 1.0,
    }
    memory.update({centre + i: i / 512 for i in range(-16, 17)})
    for k in range(8):
        memory[svs.RECORD + k] = (k - 4) / 512
        memory[svs.SLOT + k] = (k - 4) / 512  # level 2 times gain 0.5 of an identity table
    monkeypatch.setattr(svs.subprocess, "run", fake_runner(memory))
    assert svs.check(["runner"], 100)["max_abs_err"] == 0.0
    memory[svs.SLOT] = 1.0
    assert svs.check(["runner"], 100)["max_abs_err"] > 0.9


def test_run_probes_fails_when_a_window_is_missing(monkeypatch):
    monkeypatch.setattr(
        svs.subprocess, "run", lambda cmd, **_k: subprocess.CompletedProcess(cmd, 0, "", "")
    )
    with pytest.raises(RuntimeError, match="0xc10b6"):
        svs.run_probes(["runner"], [svs.GAIN])


def test_link_or_copy_copies_where_symlinks_are_refused(tmp_path, monkeypatch):
    def refuse(*_a, **_k):
        raise OSError("symlinks need a privilege")

    source = tmp_path / "image.bin"
    source.write_bytes(b"img")
    monkeypatch.setattr(svs.Path, "symlink_to", refuse)
    svs.link_or_copy(source, tmp_path / "copy.bin")
    assert (tmp_path / "copy.bin").read_bytes() == b"img"
    assert not (tmp_path / "copy.bin").is_symlink()


def test_build_world_places_images_and_writes_the_eeprom(tmp_path, monkeypatch):
    lle = tmp_path / "lle"
    for chip in ("FX", "ORG", "PNO", "SMP", "SY", "arm"):
        (lle / chip).mkdir(parents=True)
        (lle / chip / "image.bin").write_bytes(b"img")
    (lle / "arm" / "eeprom.bin").write_bytes(b"old")
    program = tmp_path / "Some Program.ns4p"
    program.write_bytes(b"prog")
    monkeypatch.setattr(svs.mpe, "make_image", lambda e, p, name: e + p + name.encode())
    svs.build_world(tmp_path / "world", lle, program)
    assert (tmp_path / "world" / "PNO" / "image.bin").read_bytes() == b"img"
    assert (tmp_path / "world" / "arm" / "eeprom.bin").read_bytes() == b"oldprogSome Program"
    assert (lle / "arm" / "eeprom.bin").read_bytes() == b"old"
