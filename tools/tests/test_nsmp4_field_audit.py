"""Tests for `tools/nsmp4_field_audit.py`."""

from __future__ import annotations

import os
import struct
from pathlib import Path

import nsmp4_field_audit as mod
import testskip


def _make_nsmp4(chunks: list[tuple[bytes, bytes]]) -> bytes:
    out = bytearray(0x3C)
    out[0x2C:0x30] = b"NSMP"
    for cid, (tag, payload) in enumerate(chunks):
        out.extend(tag)
        out.extend(struct.pack(">II", cid, len(payload)))
        out.extend(payload)
    return bytes(out)


def test_scan_atem_counts_and_threshold() -> None:
    code = bytearray(0x0A0010)
    code[0x16560:0x16568] = b"atem\x01\x00\x00\x00"
    code[0x20000:0x20004] = b"atem"
    res = mod.scan_atem(bytes(code))
    assert res["total"] == 2
    assert res["aligned"] == 2
    assert res["at_or_above_c00a0000"] == []
    assert res["atem_v1_addrs"] == [0xC0016560]

    code[0x0A0000:0x0A0004] = b"atem"
    res2 = mod.scan_atem(bytes(code))
    assert res2["at_or_above_c00a0000"] == [0xC00A0000]


def test_audit_samples_synthetic() -> None:
    sty_a = bytearray(108)
    sty_a[94] = 1
    sty_b = bytearray(108)
    sty_b[94] = 1
    sty_b[95] = 1
    sty_b[96:105] = bytes([57, 39, 53, 68, 34, 49, 91, 32, 43])

    def stk(val: float) -> bytes:
        buf = bytearray(0x44)
        struct.pack_into(">f", buf, 0x3E, val)
        return bytes(buf)

    s1 = _make_nsmp4([(b"\x00sty", bytes(sty_a)), (b"\x00stk", stk(20.0)), (b"\x00stk", stk(0.0))])
    s2 = _make_nsmp4([(b"\x00sty", bytes(sty_b)), (b"\x00stk", stk(1.5)), (b"\x00stk", stk(12.25))])
    res = mod.audit_samples([("Samp Lib/Bass/A.nsmp4", s1), ("Samp Lib/Choir/B.nsmp4", s2)])
    assert res["nsmp4_count"] == 2
    assert res["sty_108_count"] == 2
    assert res["sty_108_tail_counts"] == [1, 1]
    assert res["sty_108_reserved_zero"] is True
    assert res["stk_total"] == 4
    assert res["stk_eq_20"] == 1
    assert res["stk_eq_0"] == 1
    assert res["stk_other_strokes"] == 2
    assert res["stk_other_files"] == 1
    assert res["stk_other_min"] == 1.5
    assert res["stk_other_max"] == 12.25
    assert res["stk_other_categories"] == {"Choir": 1}


def test_audit_local_factory_and_arm_image() -> None:
    code_path = Path("target/fw_unpacked/bank0_CODE.bin")
    backup_path = Path(
        os.environ.get(
            "NS4_FACTORY_BACKUP", ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"
        )
    )
    if not code_path.is_file() or not backup_path.is_file():
        testskip.skip("local bank0_CODE.bin or factory .ns4b not present")

    atem = mod.scan_atem(code_path.read_bytes())
    assert atem["total"] == 61
    assert atem["aligned"] == 61
    assert atem["at_or_above_c00a0000"] == []
    assert 0xC0016560 in atem["atem_v1_addrs"]

    audit = mod.audit_samples(mod.load_backup_samples(backup_path))
    assert audit["nsmp4_count"] == 195
    assert audit["sty_108_count"] == 23
    assert audit["sty_108_tail_counts"] == [16, 7]
    assert audit["sty_108_reserved_zero"] is True
    assert audit["stk_total"] == 7418
    assert audit["stk_eq_20"] == 5442
    assert audit["stk_eq_0"] == 32
    assert audit["stk_other_strokes"] == 1944
    assert audit["stk_other_files"] == 51
    assert audit["stk_other_categories"] == {
        "Bass": 16,
        "Choir": 2,
        "Guitar_Plucked": 17,
        "Percussion Tuned": 16,
    }
