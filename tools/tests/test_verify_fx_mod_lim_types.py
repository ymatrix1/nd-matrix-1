"""Unit tests for `tools/verify_fx_mod_lim_types.py`."""

from __future__ import annotations

import struct
from pathlib import Path

import testskip
import verify_fx_mod_lim_types as v


def test_wah9_c16_law_matches_versioned_fits_csv() -> None:
    count, max_err, errors = v.verify_wah9_c16_law(v.DEFAULT_FITS)
    assert count == 11
    assert max_err == 0.0
    assert errors == []


def test_verify_ui_strings_detects_match_and_mismatch() -> None:
    buf = bytearray(b"\x00" * 64)
    buf[4:10] = b"Hello\x00"
    buf[16:22] = b"World\x00"
    assert v.verify_ui_strings(bytes(buf), ((4, "Hello"), (16, "World"))) == []
    errs = v.verify_ui_strings(bytes(buf), ((4, "Wrong"), (16, "World")))
    assert len(errs) == 1
    assert "0x4" in errs[0]


def test_verify_wah9_c16_law_detects_bad_knot(tmp_path: Path) -> None:
    bad_word = struct.unpack("<I", struct.pack("<f", 0.5))[0]
    fits = tmp_path / "fits.csv"
    fits.write_text(
        "slot,type,id,list,entry,ctx,n,form,float,a,b,c,err,samples,kinds\n"
        f"Fx1,9,Edt_Effects_kFx1RateClkDiv,0xc04414c4,0,-16,1,linear,1,0,0.0078125,0,0,1:{bad_word:#010x},all\n",
        encoding="utf-8",
    )
    count, max_err, errors = v.verify_wah9_c16_law(fits)
    assert count == 1
    assert max_err > 0.4
    assert len(errors) == 2  # the knot, and RATE_9 no longer matches


def test_a_changed_rust_knot_is_caught(tmp_path: Path) -> None:
    src = v.DEFAULT_RUST.read_text(encoding="utf-8")
    start = src.index("const RATE_9:")
    changed = src[:start] + src[start:].replace("0x3e780000", "0x3f780000", 1)
    assert changed != src
    rust = tmp_path / "fw_mod1_data.rs"
    rust.write_text(changed, encoding="utf-8")
    _, _, errors = v.verify_wah9_c16_law(v.DEFAULT_FITS, rust)
    assert errors


def test_ui_strings_match_local_v166_bank0_code() -> None:
    if not v.DEFAULT_CODE.is_file():
        testskip.skip("needs OS v1.66 bank0_CODE.bin")
    data = v.DEFAULT_CODE.read_bytes()
    assert v.verify_ui_strings(data, v.AMP_SIM_STRINGS) == []
    assert v.verify_ui_strings(data, v.DELAY_FB_FX_STRINGS) == []
