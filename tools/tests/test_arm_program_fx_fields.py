"""Unit tests for tools/arm_program_fx_fields.py."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import arm_program_fx_fields as m


def _synthetic_program() -> bytes:
    buf = bytearray(48 + 820)
    buf[48] = 0x2C
    for off in m.FX_BLOCK_OFFSETS.values():
        buf[48 + off] = 0x36
    return bytes(buf)


def _read_bits(data: bytes, bit_pos: int, width: int) -> int:
    val = 0
    for k in range(width):
        byte = data[48 + (bit_pos + k) // 8]
        bit = 7 - (bit_pos + k) % 8
        val = (val << 1) | ((byte >> bit) & 1)
    return val


def test_patch_fx_block_writes_every_field_including_split_reverb_type() -> None:
    base = m.FX_BLOCK_OFFSETS["synth_a"]
    patched = m.patch_fx_block(_synthetic_program(), base)
    for f in m.FX_FIELDS:
        got = _read_bits(patched, base * 8 + f.bit, f.width)
        assert got == f.value, f.name
        if f.extra_bit is not None:
            got_extra = _read_bits(patched, base * 8 + f.extra_bit, f.extra_width)
            assert got_extra == f.extra_value, f.name
    assert m.expected_value(next(f for f in m.FX_FIELDS if f.name == "reverb_type4")) == 11


def test_check_results_reports_matches_and_mismatches() -> None:
    got = {f.name: [0, m.expected_value(f)] for f in m.FX_FIELDS}
    got["amp_mode"] = [0, 1]
    rows = m.check_results(got)
    by_name = {r["field"]: r for r in rows}
    assert by_name["reverb_type4"]["match"] == 1
    assert by_name["amp_mode"]["match"] == 0
