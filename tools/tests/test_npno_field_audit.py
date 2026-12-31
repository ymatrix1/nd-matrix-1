"""Tests for `tools/npno_field_audit.py`."""

from __future__ import annotations

import os
import struct
from pathlib import Path

import npno_field_audit as mod
import testskip


def _make_npno(
    label: bytes,
    t338: bytes,
    t448: bytes,
    t4c9: bytes,
    v5cc: int = 0,
    channels: int = 1,
    stroke_npages: tuple[int, ...] = (),
) -> bytes:
    page_bytes = 1022 * channels
    data_start = 0x1000
    total_data = sum(n * page_bytes for n in stroke_npages)
    buf = bytearray(max(0x700, data_start + total_data))
    buf[0x2C:0x30] = b"CNSP"
    struct.pack_into(">H", buf, 0x42, 0x464)
    buf[0x88 : 0x88 + len(label)] = label
    buf[0x338 : 0x338 + len(t338)] = t338
    buf[0x54C : 0x54C + len(t338)] = t338
    buf[0x448 : 0x448 + len(t448)] = t448
    buf[0x4C9 : 0x4C9 + len(t4c9)] = t4c9
    buf[0x5CC] = v5cc
    struct.pack_into(">H", buf, 0x064A, channels)
    struct.pack_into(">H", buf, 0x064C, len(stroke_npages))
    cur = data_start
    for idx, npages in enumerate(stroke_npages):
        rec_off = 0x0756 + idx * 0x76
        struct.pack_into(">I", buf, rec_off + 8, cur - 0x2C)
        struct.pack_into(">H", buf, rec_off + 18, npages)
        cur += npages * page_bytes
    return bytes(buf)


def test_check_arm_version_literal() -> None:
    code = bytearray(0x0B90DC)
    struct.pack_into("<I", code, 0x0B90D8, 0x464)
    res = mod.check_arm_version_literal(bytes(code))
    assert res == {"addr": 0xC00B90D8, "value": 0x464}


def test_audit_npnos_synthetic() -> None:
    t338 = bytes([1] * 128)
    t448 = bytes([0, 127, 128] + [0] * 125)
    t4c9 = bytes([80] * 64 + [20] * 64)
    a = _make_npno(b"Stw B\x00", t338, t448, t4c9, v5cc=0, channels=2, stroke_npages=(1, 2))
    b = _make_npno(
        b"\x00", t338, bytes([0] * 128), bytes([30] * 128), v5cc=0, channels=1, stroke_npages=(1,)
    )
    res = mod.audit_npnos([("A.npno", a), ("B.npno", b)])
    assert res["npno_count"] == 2
    assert res["ver_0x464_count"] == 2
    assert res["labels_nonempty"] == 1
    assert res["label_non_ascii"] == 0
    assert res["label_trailing_nonzero"] == 0
    assert res["channels_dist"] == {1: 1, 2: 1}
    assert res["stroke_count"] == 3
    assert res["stroke_pairs"] == 1
    assert res["exact_stride_pairs"] == 1
    assert res["bad_page_bounds"] == 0
    assert res["eq_338_54c"] == 2
    assert res["vals_448"] == [0, 127, 128]
    assert res["zero_5cc"] == 2
    assert res["nonzero_4c9"] == 2
    assert res["c4c9_ranges"] == {"A.npno": (20, 80), "B.npno": (30, 30)}


def test_audit_local_factory_and_arm_image() -> None:
    code_path = Path("target/fw_unpacked/bank0_CODE.bin")
    backup_path = Path(
        os.environ.get(
            "NS4_FACTORY_BACKUP", ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"
        )
    )
    if not code_path.is_file() or not backup_path.is_file():
        testskip.skip("local bank0_CODE.bin or factory .ns4b not present")

    lit = mod.check_arm_version_literal(code_path.read_bytes())
    assert lit["value"] == 0x464

    res = mod.audit_npnos(mod.load_backup_npnos(backup_path))
    assert res["npno_count"] == 38
    assert res["ver_0x464_count"] == 38
    assert res["labels_nonempty"] == 30
    assert res["label_non_ascii"] == 0
    assert res["label_trailing_nonzero"] == 0
    assert res["channels_dist"] == {1: 17, 2: 21}
    assert res["stroke_count"] == 20008
    assert res["stroke_pairs"] == 19970
    assert res["exact_stride_pairs"] == 19970
    assert res["bad_page_bounds"] == 0
    assert res["eq_338_54c"] == 38
    assert res["vals_448"] == [0, 127, 128]
    assert res["zero_5cc"] == 38
    assert res["nonzero_4c9"] == 38
    ranges = res["c4c9_ranges"]
    assert isinstance(ranges, dict)
    assert ranges["Piano/Digital/Ballad EP1 Med 6.0.npno"] == (20, 80)
    assert ranges["Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno"] == (27, 50)
    assert ranges["Piano/Grand/Studio Grand 2 Med 6.2.npno"] == (10, 70)
