"""Tests for `tools/verify_fx_amp_eq_drive.py`."""

from __future__ import annotations

import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import verify_fx_amp_eq_drive as v  # noqa: E402


def test_amp_type_strings_match_bank0_code() -> None:
    """Verify synthetic buffer and real OS v1.66 `bank0_CODE.bin` when present."""
    base = 0x2CC6CC
    buf = bytearray(b"\x00" * 0x100)
    for off, text in v.AMP_TYPE_STRINGS_V166:
        rel = off - base
        buf[rel : rel + len(text) + 1] = text.encode("ascii") + b"\x00"
    assert v.check_amp_type_strings(bytes(buf), base_shift=-base) == []

    bad = bytearray(buf)
    bad[v.LP24_OFFSET_V166 - base : v.LP24_OFFSET_V166 - base + 4] = b"LP12"
    diffs = v.check_amp_type_strings(bytes(bad), base_shift=-base)
    assert len(diffs) == 1 and "LP24" in diffs[0]

    for candidate in (
        Path("target/fw_unpacked/bank0_CODE.bin"),
        Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin"),
    ):
        if candidate.is_file():
            assert v.check_amp_type_strings(candidate.read_bytes()) == []
            break


def test_drive_fallback_constants_and_soft_limit() -> None:
    consts = v.parse_drive_fallback_constants()
    res = v.check_drive_fallback_bounds(consts)
    assert res["amp_laws_count"] == 6
    assert res["bound_diffs"] == 0
    assert abs(float(res["knee_dbfs"]) - (-4.4)) < 0.05
    assert abs(float(res["ceiling_dbfs"]) - (-2.5)) < 0.05
