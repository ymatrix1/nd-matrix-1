"""Tests for tools/verify_piano_downstream.py using synthetic in-memory fixtures."""

from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_piano_downstream as vpd


def _put_dm(buf: bytearray, dm_addr: int, word: int) -> None:
    struct.pack_into("<I", buf, 4 * dm_addr, word)


def _put_short(buf: bytearray, pc: int, word: int) -> None:
    struct.pack_into("<H", buf, 2 * pc, word)


def _fake_consts() -> dict[str, int | float]:
    return {
        "SMP_RING_PER_BUS_WORD": 2.0**-29,
        "FX_MASTER_GAIN_WORD": 0x3E3F_1412,
        "FX_DAC_CLIP_WORD": 0x3F7F_BE77,
    }


def test_parse_rust_constants_reads_downstream_rs() -> None:
    consts = vpd.parse_rust_constants(vpd.DOWNSTREAM_RS.read_text(encoding="utf-8"))
    assert consts["SMP_RING_PER_BUS_WORD"] == 2.0**-29
    assert consts["FX_MASTER_GAIN_WORD"] == 0x3E3F_1412
    assert consts["FX_DAC_CLIP_WORD"] == 0x3F7F_BE77


def test_verify_smp_sram_accepts_expected_and_rejects_drift() -> None:
    sram = bytearray(0x40_0000)
    _put_short(sram, vpd.SMP_POST_SHIFT_PC, 0xFFE3)  # -29
    _put_dm(sram, vpd.SMP_POST_GAIN_DM, 0x3F80_0000)
    assert vpd.verify_smp_sram(sram, _fake_consts()) == []

    _put_short(sram, vpd.SMP_POST_SHIFT_PC, 0xFFE1)  # -31
    errs = vpd.verify_smp_sram(sram, _fake_consts())
    assert any("SMP PC 0x1C0921" in e for e in errs)
    assert any("SMP_RING_PER_BUS_WORD" in e for e in errs)

    _put_short(sram, vpd.SMP_POST_SHIFT_PC, 0xFFE3)
    _put_dm(sram, vpd.SMP_POST_GAIN_DM, 0x3F00_0000)
    errs = vpd.verify_smp_sram(sram, _fake_consts())
    assert any("SMP DM(0x94098)" in e for e in errs)


def test_verify_fx_sram_accepts_expected_and_rejects_drift() -> None:
    sram = bytearray(0x40_0000)
    _put_dm(sram, vpd.FX_MASTER_GAIN_DM, 0x3E3F_1412)
    _put_dm(sram, vpd.FX_MASTER_AUX_DM, 0x3F80_0000)
    _put_dm(sram, vpd.FX_MASTER_LEVEL_DM, 0x0000_0000)
    _put_short(sram, vpd.FX_DAC_CLIP_PC + 1, 0x3F7F)
    _put_short(sram, vpd.FX_DAC_CLIP_PC + 2, 0xBE77)
    assert vpd.verify_fx_sram(sram, _fake_consts()) == []

    _put_dm(sram, vpd.FX_MASTER_GAIN_DM, 0x3E00_0000)
    _put_dm(sram, vpd.FX_MASTER_LEVEL_DM, 0x3F80_0000)
    errs = vpd.verify_fx_sram(sram, _fake_consts())
    assert any("0xB651A" in e for e in errs)
    assert any("0xB6518" in e for e in errs)


def test_verify_boot_log_checks_master_absent_and_layer_gates(tmp_path: Path) -> None:
    rows = []
    for dm in vpd.LAYER_A_PIANO_DMS:
        rows.append({"phase": "boot", "chip": "FX", "dm": dm, "w2": vpd.SENTINEL_NEG_0_05})
        rows.append({"phase": "settle 3", "chip": "FX", "dm": dm, "w2": vpd.FLOAT_ONE})
    for dm in vpd.SMP_GATE_WRITE_DMS:
        rows.append({"phase": "boot", "chip": "SMP", "dm": dm, "w2": vpd.FLOAT_ONE})
        rows.append({"phase": "settle 5", "chip": "SMP", "dm": dm, "w2": vpd.FLOAT_ZERO})
    log = tmp_path / "boot_log.jsonl"
    log.write_text("\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8")
    assert vpd.verify_boot_log(log) == []

    rows.append({"phase": "settle 1", "chip": "FX", "dm": "0xb6518", "w2": vpd.FLOAT_ONE})
    log.write_text("\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8")
    errs = vpd.verify_boot_log(log)
    assert any("0xB6518" in e for e in errs)
