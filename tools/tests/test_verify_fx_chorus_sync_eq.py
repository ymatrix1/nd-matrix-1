"""Tests for `tools/verify_fx_chorus_sync_eq.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import verify_fx_chorus_sync_eq as v  # noqa: E402


def test_delay_chorus_constants_and_amount_law() -> None:
    consts = v.parse_delay_chorus_constants()
    res = v.check_delay_chorus_constants(consts)
    assert res["const_bad"] == 0
    assert res["fb_checked"] == 256
    assert res["fb_bad"] == 0


def test_delay_chorus_mutation_detected() -> None:
    consts = v.parse_delay_chorus_constants()
    bad = dict(consts)
    bad["amount_at_full"] = int(consts["amount_at_full"]) + 1  # type: ignore[arg-type]
    res = v.check_delay_chorus_constants(bad)
    assert res["const_bad"] > 0
    assert res["fb_bad"] > 0


def test_delay_sync_tables_match_verified_hashes() -> None:
    divs, rats = v.parse_delay_sync_tables()
    hashes = v.check_sync_hashes(divs, rats)
    assert hashes == {"division_ok": True, "ratio_ok": True}


def test_delay_sync_table_mutation_detected() -> None:
    divs, rats = v.parse_delay_sync_tables()
    divs_bad = list(divs)
    divs_bad[0] ^= 1
    rats_bad = list(rats)
    rats_bad[0] ^= 1
    assert v.check_sync_hashes(divs_bad, rats) == {"division_ok": False, "ratio_ok": True}
    assert v.check_sync_hashes(divs, rats_bad) == {"division_ok": True, "ratio_ok": False}


def test_eq_laws_match_committed_fx_param_fits() -> None:
    res = v.check_eq_laws_csv()
    for kind in ("piano", "synth", "organ"):
        m = res[kind]
        assert m["counts"] == 13.0
        assert m["shelf_gain_abs"] < 4e-4
        assert m["shelf_pole_abs"] < 3e-5
        assert m["bass_smoother_abs"] < 4e-6
        assert m["mid_b_rel"] < 3e-3
        assert m["mid_c_rel"] < 3e-3
        assert m["mid_d_rel"] < 3e-3


def test_eq_smooth_k_parsed() -> None:
    assert v.parse_eq_smooth_k() == 0x3F7D_A3C2


def test_compare_sram_parcels_synthetic_and_mutation() -> None:
    c1 = bytes(range(64))
    c2 = bytearray(c1)
    assert v.compare_sram_parcels(c1, bytes(c2), 0, 0, 16) == []
    c2[6] ^= 0xFF
    assert v.compare_sram_parcels(c1, bytes(c2), 0, 0, 16) == [3]


def test_find_arm_bl_synthetic() -> None:
    target = v.D2F_VA
    va = v.EXPECTED_D2F_BL_VA
    imm24 = ((target - (va + 8)) >> 2) & 0x00FF_FFFF
    insn = 0xEB00_0000 | imm24
    buf = bytearray(b"\x00" * (va - v.ARM_VA_BASE + 16))
    struct.pack_into("<I", buf, va - v.ARM_VA_BASE, insn)
    assert v.find_arm_bl(bytes(buf), va - 4, va + 8, target) == [va]
    assert v.find_arm_bl(bytes(buf), va - 4, va + 8, target + 4) == []
