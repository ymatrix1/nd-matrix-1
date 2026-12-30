"""Unit and negative mutation tests for `tools/verify_lle_fx_wave15.py`."""

from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import verify_lle_fx_wave15 as v  # noqa: E402


def _make_image(words: dict[int, int], size_words: int = 0x100) -> bytes:
    buf = bytearray(size_words * 4)
    for addr, val in words.items():
        struct.pack_into("<I", buf, addr * 4, val)
    return bytes(buf)


def test_parse_row_constants_and_verify_row_map() -> None:
    src = "pub(super) const ROW_FOO: &[(i32, u32)] = &[(-2, 0xdeadbeef), (0, 0x12345678)];"
    rows = v.parse_row_constants(src)
    assert rows == {"ROW_FOO": [(-2, 0xDEADBEEF), (0, 0x12345678)]}

    good = _make_image({0x10 - 2: 0xDEADBEEF, 0x10: 0x12345678})
    checked, errs = v.verify_row_map(good, rows, {"ROW_FOO": 0x10})
    assert checked == 2 and errs == []

    # Negative mutation: flip one bit in the image
    bad = _make_image({0x10 - 2: 0xDEADBEEF, 0x10: 0x12345679})
    checked, errs = v.verify_row_map(bad, rows, {"ROW_FOO": 0x10})
    assert checked == 2 and len(errs) == 1


def test_apply_boot_log_overlays_only_matching_chip_and_core(tmp_path: Path) -> None:
    img = _make_image({0x20: 0x11111111, 0x21: 0x22222222})
    log = tmp_path / "boot_log.jsonl"
    log.write_text(
        "\n".join(
            [
                json.dumps({"chip": "FX", "core": 1, "dm": "0x20", "w2": "0xaaaaaaaa"}),
                json.dumps({"chip": "FX", "core": 2, "dm": "0x21", "w2": "0xbbbbbbbb"}),
                json.dumps({"chip": "PNO", "core": 1, "dm": "0x21", "w2": "0xcccccccc"}),
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    out = v.apply_boot_log(img, log, chip="FX", core=1)
    assert v.rd32(out, 0x20) == 0xAAAAAAAA
    assert v.rd32(out, 0x21) == 0x22222222


def test_verify_compressor_image_catches_row_diff_and_law_write(tmp_path: Path) -> None:
    base_words: dict[int, int] = {}
    for i1 in v.COMPRESSOR_ROWS:
        for off in range(-0x20, -6):
            base_words[i1 + off] = 0x3F800000
    good_img = _make_image(base_words, size_words=0xB0200)
    clean_log = tmp_path / "clean.jsonl"
    clean_log.write_text(
        json.dumps({"chip": "FX", "core": 1, "dm": hex(v.COMPRESSOR_ROWS[0] - 0x1F), "w2": "0x1"})
        + "\n",
        encoding="utf-8",
    )
    assert v.verify_compressor_image(good_img, clean_log) == []

    # Negative mutation 1: row 1 differs from row 0
    bad_words = dict(base_words)
    bad_words[v.COMPRESSOR_ROWS[1] - 0x15] = 0x40000000
    bad_img = _make_image(bad_words, size_words=0xB0200)
    assert len(v.verify_compressor_image(bad_img, clean_log)) == 1

    # Negative mutation 2: ARM writes a gain-law offset (-0x15)
    bad_log = tmp_path / "bad.jsonl"
    bad_log.write_text(
        json.dumps({"chip": "FX", "core": 1, "dm": hex(v.COMPRESSOR_ROWS[0] - 0x15), "w2": "0x1"})
        + "\n",
        encoding="utf-8",
    )
    assert len(v.verify_compressor_image(good_img, bad_log)) == 1


def test_main_skips_cleanly_when_images_absent(tmp_path: Path) -> None:
    rc = v.main(
        [
            "--fx-core1",
            str(tmp_path / "missing.bin"),
            "--boot-log",
            str(tmp_path / "missing.jsonl"),
        ]
    )
    assert rc == 0


def test_vibe_depth_formula_bounds() -> None:
    assert abs(v.vibe_depth(0, (70, 30, 127, 128.0)) - 70.0 / 128.0) < 1e-7
    assert abs(v.vibe_depth(127, (70, 30, 127, 128.0)) - 40.0 / 128.0) < 1e-7
