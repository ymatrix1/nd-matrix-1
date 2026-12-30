"""Unit tests (including negative mutation tests) for `tools/verify_lle_organ_piano_wave15.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import verify_lle_organ_piano_wave15 as mod


def _encode_ldr_pc_rel(from_addr: int, pool_addr: int, rd: int = 3) -> int:
    delta = pool_addr - (from_addr + 8)
    u = 1 if delta >= 0 else 0
    imm = abs(delta)
    assert imm < 0x1000
    return 0xE51F0000 | (u << 23) | (rd << 12) | imm


def _encode_bl(from_addr: int, target_addr: int) -> int:
    delta = target_addr - (from_addr + 8)
    assert delta % 4 == 0
    imm24 = (delta >> 2) & 0x00FFFFFF
    return 0xEB000000 | imm24


def _synthetic_image() -> bytes:
    # Large enough to hold DRAWBAR_TABLE_ADDR (0xC02B0EC0) + 36 bytes.
    buf = bytearray(0x2B0F00)
    curve = (0, 3, 6, 13, 22, 39, 62, 87, 127)
    struct.pack_into("<9I", buf, mod.DRAWBAR_TABLE_ADDR - mod.ARM_BASE, *curve)

    # Literal pool entries pointing to DRAWBAR_TABLE_ADDR, placed near each LDR site.
    pools = (0xC00BDC94 + 0x100, 0xC00BE3AC + 0x100, 0xC022AFE8 + 0x100)
    for site, pool in zip(mod.EXPECTED_DRAWBAR_LDRS, pools, strict=True):
        struct.pack_into("<I", buf, pool - mod.ARM_BASE, mod.DRAWBAR_TABLE_ADDR)
        struct.pack_into("<I", buf, site - mod.ARM_BASE, _encode_ldr_pc_rel(site, pool))

    for caller in mod.EXPECTED_PIPE_VIB_CALLERS:
        struct.pack_into("<I", buf, caller - mod.ARM_BASE, _encode_bl(caller, mod.PIPE_VIBRATO_FN))

    for ref in mod.EXPECTED_TIMER_LIT_REFS:
        struct.pack_into("<I", buf, ref - mod.ARM_BASE, mod.TIMER_CLOCK_LITERAL)

    return bytes(buf)


def _sample_sources() -> dict[str, str]:
    return {
        "drawbar_rs": (
            "pub const FIRMWARE_DRAWBAR_CURVE: [u8; 9] = [0, 3, 6, 13, 22, 39, 62, 87, 127];"
        ),
        "rotor_arm_rs": "pub const TICK_HZ: f64 = 24_000.0;",
        "npno_level_rs": "const RELEASE_CODES_FIELD: usize = 0x72;",
        "volume_smooth_rs": "const POLE: f32 = f32::from_bits(0x3F7E_B851);",
    }


def test_parsers_read_live_repo_sources() -> None:
    curve = mod.parse_drawbar_curve(mod.DEFAULT_DRAWBAR_RS.read_text(encoding="utf-8"))
    assert curve == (0, 3, 6, 13, 22, 39, 62, 87, 127)
    assert mod.parse_tick_hz(mod.DEFAULT_ROTOR_ARM_RS.read_text(encoding="utf-8")) == 24_000.0
    assert (
        mod.parse_release_codes_field(mod.DEFAULT_NPNO_LEVEL_RS.read_text(encoding="utf-8")) == 0x72
    )
    assert (
        mod.parse_volume_pole_word(mod.DEFAULT_VOL_SMOOTH_RS.read_text(encoding="utf-8"))
        == 0x3F7EB851
    )


def test_synthetic_image_passes_all_checks() -> None:
    code = _synthetic_image()
    fx = struct.pack("<I", 0x3F7EB851)
    report = mod.verify_images(code, fx_sram=fx, **_sample_sources())
    assert report.ok
    assert report.drawbar_table_ok
    assert report.drawbar_ldr_sites == mod.EXPECTED_DRAWBAR_LDRS
    assert report.pipe_vibrato_callers == mod.EXPECTED_PIPE_VIB_CALLERS
    assert report.fx_pole_hits == 1


def test_negative_mutation_drawbar_table_fails() -> None:
    code = bytearray(_synthetic_image())
    struct.pack_into("<I", code, mod.DRAWBAR_TABLE_ADDR - mod.ARM_BASE + 4, 99)
    report = mod.verify_images(bytes(code), **_sample_sources())
    assert not report.drawbar_table_ok
    assert not report.ok


def test_negative_mutation_pipe_caller_fails() -> None:
    code = bytearray(_synthetic_image())
    struct.pack_into("<I", code, mod.EXPECTED_PIPE_VIB_CALLERS[0] - mod.ARM_BASE, 0xE1A00000)
    report = mod.verify_images(bytes(code), **_sample_sources())
    assert not report.ok
    assert len(report.pipe_vibrato_callers) == len(mod.EXPECTED_PIPE_VIB_CALLERS) - 1


def test_negative_mutation_fx_pole_missing_fails() -> None:
    code = _synthetic_image()
    report = mod.verify_images(code, fx_sram=b"\x00" * 16, **_sample_sources())
    assert not report.ok
    assert report.fx_pole_hits == 0


def test_skip_missing_returns_zero(tmp_path: Path) -> None:
    rc = mod.main([str(tmp_path / "does-not-exist.bin"), "--skip-missing"])
    assert rc == 0
