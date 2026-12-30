"""Tests for `tools/verify_fx_mod1rate_delay_ens.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import verify_fx_mod1rate_delay_ens as v  # noqa: E402


def test_mod1_rate_endpoints_match_rm_rate_128() -> None:
    rm_tab = v.parse_rm_rate_128()
    lo_w, hi_w = v.parse_mod1_rate_endpoints()
    assert (lo_w, hi_w) == (rm_tab[0], rm_tab[127])
    assert (lo_w, hi_w) == (0x0003_8400, 0x0FB6_3B00)


def test_fx_mod1_dense_matches_rm_and_lfo_laws() -> None:
    rm_tab = v.parse_rm_rate_128()
    res = v.check_mod1_rate_dense(rm_tab)
    assert res["rm_dense_checked"] == 42
    assert res["rm_dense_bad"] == 0
    assert res["lfo_dense_checked"] == 42
    assert res["lfo_dense_bad"] == 0


def test_check_rm_table_in_code_synthetic() -> None:
    rm_tab = [0x100 * i for i in range(128)]
    buf = bytearray(b"\x00" * 16)
    buf.extend(struct.pack("<128I", *(w >> 8 for w in rm_tab)))
    assert v.check_rm_table_in_code(rm_tab, bytes(buf), offset=16) == 0
    rm_tab_bad = list(rm_tab)
    rm_tab_bad[5] ^= 0x100
    assert v.check_rm_table_in_code(rm_tab_bad, bytes(buf), offset=16) == 1


def test_fw_delay_ens_constants_and_amount_law() -> None:
    consts = v.parse_delay_ens_constants()
    res = v.check_delay_ens_constants(consts)
    assert res["const_bad"] == 0
    assert res["fb_checked"] == 256
    assert res["fb_bad"] == 0
