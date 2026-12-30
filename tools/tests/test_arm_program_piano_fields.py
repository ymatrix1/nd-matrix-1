"""Unit tests for tools/arm_program_piano_fields.py."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import arm_program_piano_fields as m


def _synthetic_program() -> bytes:
    buf = bytearray(48 + 327)
    buf[48] = 0x2C
    buf[48 + 180] = 0x0C
    for off in m.PIANO_BLOCK_OFFSETS.values():
        buf[48 + off] = 0x0B
    return bytes(buf)


def _read_bits(data: bytes, bit_pos: int, width: int) -> int:
    val = 0
    for k in range(width):
        byte = data[48 + (bit_pos + k) // 8]
        bit = 7 - (bit_pos + k) % 8
        val = (val << 1) | ((byte >> bit) & 1)
    return val


def test_patch_piano_block_writes_every_field() -> None:
    base = m.PIANO_BLOCK_OFFSETS["piano_a"]
    patched = m.patch_piano_block(_synthetic_program(), base)
    for f in m.PIANO_FIELDS:
        got = _read_bits(patched, base * 8 + f.bit, f.width)
        assert got == f.value, f.name


def test_patch_piano_block_rejects_wrong_tag() -> None:
    bad = bytearray(_synthetic_program())
    bad[48 + m.PIANO_BLOCK_OFFSETS["piano_a"]] = 0x00
    with pytest.raises(ValueError, match="0x0B"):
        m.patch_piano_block(bytes(bad), m.PIANO_BLOCK_OFFSETS["piano_a"])


def test_check_results_reports_matches_and_mismatches() -> None:
    got = {f.name: [0, f.value] for f in m.PIANO_FIELDS}
    got["kEq"] = [0, 1]
    rows = m.check_results(got)
    by_name = {r["field"]: r for r in rows}
    assert by_name["kBank"]["match"] == 1
    assert by_name["kAcoustic"]["match"] == 1
    assert by_name["kEq"]["match"] == 0


def test_check_results_rejects_value_already_in_baseline() -> None:
    got = {f.name: [0, f.value] for f in m.PIANO_FIELDS}
    baseline = {f.name: [0] for f in m.PIANO_FIELDS}
    # Simulate a layer that already held kPedalNoise=0 in the unpatched control.
    baseline["kPedalNoise"] = [0]
    rows = m.check_results(got, baseline=baseline)
    by_name = {r["field"]: r for r in rows}
    assert by_name["kBank"]["match"] == 1
    assert by_name["kPedalNoise"]["match"] == 0
