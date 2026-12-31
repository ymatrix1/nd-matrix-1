"""Unit tests for tools/verify_fx_delay_master.py."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_fx_delay_master as v  # noqa: E402


def test_committed_data_checks_pass() -> None:
    assert v.check_delay_time_csv() == []
    assert v.check_compressor_row_csv() == []
    assert v.check_master_clip_constant() == []


def test_arm_sync_tables_verifier_detects_mismatch(tmp_path: Path) -> None:
    fake_code = bytearray(v.SYNC_RATIO_ADDR - v.ARM_CODE_BASE + 17 * 4)
    code_path = tmp_path / "bank0_CODE.bin"
    code_path.write_bytes(fake_code)
    errs = v.check_arm_sync_tables(code_path)
    assert len(errs) == 2


def test_fx_core1_constants_verifier_synthetic(tmp_path: Path) -> None:
    words = v.load_verified_words()
    clip_word = int(words["master_clip"], 16)
    buf = bytearray(v.MASTER_SMOOTH_OFFSET + 64)
    buf[v.MASTER_CLIP_OFFSET : v.MASTER_CLIP_OFFSET + 4] = struct.pack(
        "<HH", (clip_word >> 16) & 0xFFFF, clip_word & 0xFFFF
    )
    buf[v.MASTER_SMOOTH_OFFSET : v.MASTER_SMOOTH_OFFSET + 4] = struct.pack(
        "<HH", (v.MASTER_SMOOTH_WORD >> 16) & 0xFFFF, v.MASTER_SMOOTH_WORD & 0xFFFF
    )
    buf.extend(struct.pack("<I", v.CC7_SMOOTH_WORD))
    sram_path = tmp_path / "core1_sram.bin"
    sram_path.write_bytes(buf)
    assert v.check_fx_core1_constants(sram_path) == []

    # Flip one bit in the clip immediate and confirm detection.
    buf[v.MASTER_CLIP_OFFSET] ^= 0x01
    sram_path.write_bytes(buf)
    errs = v.check_fx_core1_constants(sram_path)
    assert len(errs) == 1
    assert "master_clip" in errs[0]


def test_main_skips_missing_local_images(tmp_path: Path) -> None:
    rc = v.main(
        [
            "--code",
            str(tmp_path / "missing_code.bin"),
            "--core1-sram",
            str(tmp_path / "missing_sram.bin"),
        ]
    )
    assert rc == 0


def test_changed_rust_constants_are_caught(tmp_path: Path) -> None:
    delay = tmp_path / "fw_delay_time.rs"
    delay.write_text("pub const MAX_SAMPLES: f64 = 61_000.0;\n", encoding="utf-8")
    assert any("MAX_SAMPLES" in e for e in v.check_delay_time_csv(rs_path=delay))
    pole = tmp_path / "volume_smooth.rs"
    pole.write_text("const POLE: f32 = f32::from_bits(0x3F7E_B850);\n", encoding="utf-8")
    assert v.parse_cc7_pole_rs(pole) == 0x3F7EB850
