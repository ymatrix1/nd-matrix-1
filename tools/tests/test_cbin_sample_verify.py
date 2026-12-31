"""Tests for `tools/cbin_sample_verify.py`."""

from __future__ import annotations

import os
import struct
from pathlib import Path

import cbin_sample_verify as mod
import testskip


def _make_nsmp4(chunks: list[tuple[bytes, int, bytes]]) -> bytes:
    out = bytearray(0x3C)
    out[0x2C:0x30] = b"NSMP"
    for tag, cid, payload in chunks:
        out.extend(tag)
        out.extend(struct.pack(">II", cid, len(payload)))
        out.extend(payload)
    return bytes(out)


def _make_hdr(author: bytes) -> bytes:
    buf = bytearray(112)
    buf[76 : 76 + len(author)] = author
    return bytes(buf)


def _make_map(fine_tune: int) -> bytes:
    buf = bytearray(6)
    buf[3:6] = fine_tune.to_bytes(3, "big", signed=True)
    return bytes(buf)


def _make_stk(decay: int, loop_at_eof: bool) -> bytes:
    buf = bytearray(0x44 + 8)
    w1 = 0x100
    struct.pack_into(">I", buf, 0x12, w1)
    struct.pack_into(">H", buf, 0x29, decay)
    if loop_at_eof:
        struct.pack_into(">I", buf, 0x24, w1 + 1)
        buf.extend(struct.pack(">I", 0x0000_0001))  # 1 word frame (non-zero so not skipped)
        buf.extend(struct.pack(">I", 0x0080_0020))  # EOF sentinel at word +1
    else:
        struct.pack_into(">I", buf, 0x24, w1 + 1)
        buf.extend(struct.pack(">I", 0x0000_0001))  # frame 0 at word +0 (non-zero)
        buf.extend(struct.pack(">I", mod.STK_LOOP_SEEK_BIT))  # frame 1 at word +1
        buf.extend(struct.pack(">I", 0x0080_0020))  # EOF sentinel
    return bytes(buf)


def test_verify_samples_synthetic() -> None:
    s1 = _make_nsmp4(
        [
            (b"\x00hdr", 11, _make_hdr(b"SynthAuthor\x00")),
            (b"\x00map", 21, _make_map(-25)),
            (b"\x00sty", 17, b"\x00\x01\x00\x00"),
            (b"\x00stk", 11, _make_stk(decay=42, loop_at_eof=False)),
            (b"\x00stk", 11, _make_stk(decay=0, loop_at_eof=False)),
        ]
    )
    s2 = _make_nsmp4(
        [
            (b"\x00hdr", 11, _make_hdr(b"\x00")),
            (b"\x00map", 21, _make_map(0)),
            (b"\x00sty", 17, b"\x00\x00\x00\x00"),
            (b"\x00stk", 11, _make_stk(decay=100, loop_at_eof=True)),
        ]
    )
    res = mod.verify_samples([s1, s2])
    assert res == {
        "nsmp4_count": 2,
        "hdr_count": 2,
        "hdr_len_expected": 2,
        "hdr_b72_76_zero": 2,
        "hdr_b76_nonzero": 1,
        "hdr_author_nul_terminated": 2,
        "hdr_author_max_len": 11,
        "hdr_author_non_ascii": 0,
        "hdr_tail_nonzero": 0,
        "map_count": 2,
        "fine_tune_nonzero_values": [-25],
        "sty_count": 2,
        "sty_prefixes": {"0000": 1, "0001": 1},
        "stk_total": 3,
        "decay_nz": 2,
        "decay_distinct": 2,
        "decay_w3_gt_w1": 2,
        "decay_in_bounds": 1,
        "decay_in_bounds_bit18": 1,
        "decay_at_eof": 1,
        "decay_oob": 0,
        "sustain_in_bounds": 1,
        "sustain_in_bounds_bit18": 1,
    }


def test_scan_add_imm_7d0_synthetic() -> None:
    # ARM encoding: ADD r2, r9, #0x7D0 (imm8=0x7D, rot=14 -> rotate_right(0x7D, 28) == 0x7D0)
    add_7d0 = 0xE289_2E7D
    buf = bytearray(0x200000)
    struct.pack_into("<I", buf, 0x1D7078, add_7d0)
    struct.pack_into("<I", buf, 0x010000, add_7d0)
    res = mod.scan_add_imm_7d0(bytes(buf))
    assert res["total_hits"] == 2
    assert res["region_hits"] == [0xC01D7078]


def test_verify_local_factory_and_arm_image() -> None:
    code_path = Path(
        os.environ.get(
            "NS4_ARM_CODE_166",
            r"target/fw_unpacked/bank0_CODE.bin",
        )
    )
    backup_path = Path(
        os.environ.get(
            "NS4_FACTORY_BACKUP",
            ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b",
        )
    )
    if not code_path.is_file() or not backup_path.is_file():
        testskip.skip("local bank0_CODE.bin or factory .ns4b not present")

    res = mod.verify_samples(mod.load_backup_samples(backup_path))
    assert res["nsmp4_count"] == 195
    assert res["hdr_len_expected"] == 195
    assert res["hdr_b72_76_zero"] == 195
    assert res["hdr_b76_nonzero"] == 191
    assert res["hdr_author_nul_terminated"] == 195
    assert res["hdr_author_max_len"] == 13
    assert res["hdr_author_non_ascii"] == 0
    assert res["hdr_tail_nonzero"] == 0
    assert res["fine_tune_nonzero_values"] == [-40, -25, 7, 40]
    assert res["sty_prefixes"] == {"0000": 132, "0001": 63}
    assert res["stk_total"] == 7418
    assert res["decay_nz"] == 1914
    assert res["decay_distinct"] == 794
    assert res["decay_w3_gt_w1"] == 1914
    assert res["decay_in_bounds"] == 1504
    assert res["decay_in_bounds_bit18"] == 1504
    assert res["decay_at_eof"] == 410
    assert res["decay_oob"] == 0
    assert res["sustain_in_bounds"] == 4682
    assert res["sustain_in_bounds_bit18"] == 4682

    arm = mod.scan_add_imm_7d0(code_path.read_bytes())
    assert arm["total_hits"] == 22
    assert arm["region_hits"] == [0xC01D7078, 0xC01D7DD8, 0xC01DB034]
