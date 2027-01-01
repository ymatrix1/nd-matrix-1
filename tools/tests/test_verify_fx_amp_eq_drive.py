"""Tests for `tools/verify_fx_amp_eq_drive.py`."""

from __future__ import annotations

import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import testskip  # noqa: E402
import verify_fx_amp_eq_drive as v  # noqa: E402

ROOT = TOOLS.parent


def test_amp_type_strings_match_bank0_code() -> None:
    """The table check over a synthetic buffer, with one mutation."""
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


def test_amp_type_strings_in_real_image() -> None:
    image = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
    if not image.is_file():
        testskip.skip("target/fw_unpacked/bank0_CODE.bin is absent")
    assert v.check_amp_type_strings(image.read_bytes()) == []


def test_missing_code_path_fails(tmp_path: Path) -> None:
    assert v.main(["--code", str(tmp_path / "absent.bin")]) == 1


def test_drive_fallback_constants_and_soft_limit() -> None:
    consts = v.parse_drive_fallback_constants()
    res = v.check_drive_fallback_bounds(consts)
    assert res["amp_laws_count"] == 6
    assert res["bound_diffs"] == 0
    assert abs(float(res["knee_dbfs"]) - (-4.4)) < 0.05
    assert abs(float(res["ceiling_dbfs"]) - (-2.5)) < 0.05
