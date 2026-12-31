"""Unit and negative-mutation tests for `tools/verify_nord_sharc_pt2.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent.parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import ns4_dsp_raw as raw  # noqa: E402
import verify_nord_sharc_pt2 as mod  # noqa: E402

SAMPLE_VOICE_RS = """
pub const VOICE_BASE: u32 = 0xC_1F89;
pub const VOICE_STRIDE: u32 = 0x36;
pub const BUS_BASE: u32 = 0xB_135C;
"""

SAMPLE_LIVE_SY_RS = """
pub const FIFO_BASE: u32 = 0x9_3046;
pub const FIFO_CAP: u32 = 0x9_2180;
pub const VOICES: u32 = 56;
pub const STATE_IDLE: u32 = 0x1C_07B0;
pub const STATE_RESET: u32 = 0x1C_0794;
pub const STATE_PREPARE: u32 = 0x1C_07CD;
pub const STATE_GO: u32 = 0x1C_084C;
pub const STAGING_FIELD: u32 = 0x2F;
pub const STAGING_WORDS: u32 = 0x80;
pub const FRAME_POINTER: u32 = 0x9_3590;
pub const FRAME_DEFAULT: u32 = 0x9_32CA;
"""

SAMPLE_LIVE_SMP_RS = """
pub const FIFO_BASE: u32 = 0x9_2196;
pub const INDEX_BIAS: u32 = 0x8_0000;
pub const FIFO_CAP: u32 = 0x9_2419;
pub const ENTRY: u32 = 0x1C_11E0;
pub const STATUS_ADDR: u32 = 0x5201;
pub const RING_POINTER: u32 = 0xB_2028;
pub const RING_HALVES: [u32; 2] = [0xB_2000, 0xB_2014];
pub const UNIT_WORDS: u32 = 20;
"""

SAMPLE_PCM_RING_RS = """
const RING_FRAMES: i64 = 128;
"""

SAMPLE_DEF21489_H = """
#define PLLD2   (0x00000000)   /* PLL Divisor 2 */
#define PLLD4   (BIT_6)        /* PLL Divisor 4 */
#define PLLD8   (BIT_7)        /* PLL Divisor 8 */
#define INDIV   (BIT_8)        /* Input divider */
#define DIVEN   (BIT_9)        /* Enable PLL Divisor */
"""


def _pack_swapped(val: int) -> bytes:
    return struct.pack("<HH", (val >> 16) & 0xFFFF, val & 0xFFFF)


def _synth_raw_image(patches: list[tuple[int, bytes]], reset_entry: int) -> bytes:
    """Build a minimal raw SHARC image whose `sram_image` contains `patches` and `reset_entry`."""
    kernel = bytearray(raw.KERNEL_BYTES)
    kernel[raw.RESET_OFFSET : raw.RESET_OFFSET + 6] = raw.RESET_CALL

    # Single code block covering the patch span starting at 0x1C0000 short words (0x380000 bytes).
    code_start_byte = 0x38_0000
    max_end = max(off + len(data) for off, data in patches)
    code_len = (max_end - code_start_byte + 3) & ~3
    code = bytearray(code_len)
    for off, data in patches:
        rel = off - code_start_byte
        code[rel : rel + len(data)] = data

    short_words = code_len // 2
    blk_hdr = struct.pack("<3I", raw.CODE, short_words, code_start_byte // 2)

    # Tail: invalid tag header + 256-word IVT with JUMP reset_entry at slot 5.
    tail_hdr = struct.pack("<3I", 0, 0, 0)
    ivt = bytearray(raw.IVT_BYTES)
    jump_word = (0x06 << 40) | (reset_entry & 0xFFFFFF)
    ivt[6 * raw.RESET_SLOT : 6 * raw.RESET_SLOT + 6] = jump_word.to_bytes(6, "little")

    return bytes(kernel) + blk_hdr + bytes(code) + tail_hdr + bytes(ivt)


def _synth_tone_sram() -> bytes:
    buf = bytearray(4 * (mod.TONE_VOICE_TABLE_BASE + 16 * mod.TONE_VOICE_TABLE_STRIDE + 8))
    for c in range(mod.TONE_VOICE_TABLE_COUNT):
        idx = mod.TONE_VOICE_TABLE_BASE + c * mod.TONE_VOICE_TABLE_STRIDE
        struct.pack_into("<I", buf, 4 * idx, 0xC1F96 + c * 0x36)
        struct.pack_into("<II", buf, 4 * (idx + 2), 0xB135C, 0xB135C)
        struct.pack_into("<II", buf, 4 * (idx + 4), 0xC1F89 + c * 0x36, 0xC1F89 + c * 0x36)
    return bytes(buf)


def _synth_sy_image() -> bytes:
    patches = [
        (mod.SY_FIFO_BASE_OFF, struct.pack("<H", mod._IMM32_B0) + _pack_swapped(0x9_3046)),
        (mod.SY_INDEX_BIAS_OFF, struct.pack("<H", mod._IMM32_R3) + _pack_swapped(0x8_0000)),
        (mod.SY_STAGING_WORDS_OFF, struct.pack("<HH", mod._IMM16_L1, 0x80)),
        (mod.SY_STAGING_FIELD_OFF, struct.pack("<HH", mod._DM_DISP_R0_I3, 0x2F - 0x26)),
        (mod.SY_FRAME_DEFAULT_OFF, _pack_swapped(0x9_32CA)),
        (mod.SY_FRAME_PTR_OFF, _pack_swapped(0x9_3590)),
        (mod.SY_INIT_PHASE_OFF, _pack_swapped(0xFB00_0000)),
        (mod.SY_CREDIT_DELTA_OFF, _pack_swapped(mod.SY_CREDIT_DELTA_PTR)),
    ]
    return _synth_raw_image(patches, reset_entry=0x1C_0B2D)


def _synth_smp_image() -> bytes:
    patches = [
        (mod.SMP_FIFO_BASE_OFF, struct.pack("<H", mod._IMM32_B0) + _pack_swapped(0x9_2196)),
        (mod.SMP_INDEX_BIAS_OFF, struct.pack("<H", mod._IMM32_R3) + _pack_swapped(0x8_0000)),
        (mod.SMP_FIFO_CAP_OFF, struct.pack("<H", mod._DM_LOAD_R1) + _pack_swapped(0x9_2419)),
        (mod.SMP_RING_HALF0_OFF, struct.pack("<H", mod._IMM32_R0) + _pack_swapped(0xB_2000)),
        (mod.SMP_UNIT_WORDS_OFF, struct.pack("<H", mod._IMM32_R2) + _pack_swapped(20)),
        (mod.SMP_RING_PTR_OFF, struct.pack("<H", mod._DM_STORE_R0) + _pack_swapped(0xB_2028)),
        (mod.SMP_STATUS_ADDR_OFF, _pack_swapped(0x5201)),
    ]
    return _synth_raw_image(patches, reset_entry=0x1C_11E0)


def _synth_bank0() -> bytes:
    chunks = [struct.pack("<I", 0x1C_07B0)] * 56
    for val in (0x1C_0794, 0x1C_07CD, 0x1C_084C, 0x9_2180, 0x1C_11E0, 0x9_2419):
        chunks.append(struct.pack("<I", val))
    return b"".join(chunks)


def test_audio_bus_voice_positive_and_mutation():
    sram = _synth_tone_sram()
    res = mod.check_audio_bus_voice({"ORG/core1_sram.bin": sram}, SAMPLE_VOICE_RS)
    assert res.ok and "48/48" in res.detail

    bad = mod.check_audio_bus_voice(
        {"ORG/core1_sram.bin": sram},
        SAMPLE_VOICE_RS.replace("0xB_135C", "0xB_1364"),
    )
    assert not bad.ok


def test_live_sy_positive_and_mutation():
    img = _synth_sy_image()
    results = mod.check_live_sy_image(img, SAMPLE_LIVE_SY_RS, SAMPLE_LIVE_SMP_RS)
    assert all(r.ok for r in results)

    mutated = mod.check_live_sy_image(
        img,
        SAMPLE_LIVE_SY_RS.replace("0x9_3046", "0x9_3047"),
        SAMPLE_LIVE_SMP_RS,
    )
    assert not mutated[0].ok

    mutated_stage = mod.check_live_sy_image(
        img,
        SAMPLE_LIVE_SY_RS.replace("0x2F", "0x30"),
        SAMPLE_LIVE_SMP_RS,
    )
    assert not mutated_stage[1].ok

    mutated_frame = mod.check_live_sy_image(
        img,
        SAMPLE_LIVE_SY_RS.replace("0x9_3590", "0x9_3591"),
        SAMPLE_LIVE_SMP_RS,
    )
    assert not mutated_frame[2].ok


def test_live_smp_positive_and_mutation():
    img = _synth_smp_image()
    results = mod.check_live_smp_image(img, SAMPLE_LIVE_SMP_RS)
    assert all(r.ok for r in results)

    mut_entry = mod.check_live_smp_image(img, SAMPLE_LIVE_SMP_RS.replace("0x1C_11E0", "0x1C_11E2"))
    assert not mut_entry[0].ok

    mut_cap = mod.check_live_smp_image(img, SAMPLE_LIVE_SMP_RS.replace("0x9_2419", "0x9_241A"))
    assert not mut_cap[1].ok

    mut_ring = mod.check_live_smp_image(img, SAMPLE_LIVE_SMP_RS.replace("0xB_2028", "0xB_2029"))
    assert not mut_ring[2].ok


def test_pcm_ring_positive_and_mutation():
    img = _synth_sy_image()
    assert mod.check_pcm_ring_sy(img, SAMPLE_PCM_RING_RS).ok
    assert not mod.check_pcm_ring_sy(img, "const RING_FRAMES: i64 = 64;").ok


def test_bank0_positive_and_mutation():
    bank0 = _synth_bank0()
    res = mod.check_bank0_constants(bank0, SAMPLE_LIVE_SY_RS, SAMPLE_LIVE_SMP_RS)
    assert res.ok

    # Remove one STATE_IDLE occurrence -> count drops to 55 < 56
    bad = mod.check_bank0_constants(bank0[4:], SAMPLE_LIVE_SY_RS, SAMPLE_LIVE_SMP_RS)
    assert not bad.ok


def test_cces_def21489_positive_and_mutation(tmp_path: Path):
    inc = tmp_path / "SHARC" / "include"
    crt = tmp_path / "SHARC" / "lib" / "src" / "crt_src"
    inc.mkdir(parents=True)
    crt.mkdir(parents=True)
    (inc / "def21489.h").write_text(SAMPLE_DEF21489_H, encoding="utf-8")
    (inc / "interrupt.h").write_text(
        "#elif defined(__ADSP215xx__)\n#define ADI_CID_EMUI 0x00000000\n#else\n",
        encoding="utf-8",
    )
    (crt / "int_vector_code_214xx.asm").write_text("___int_EMUI: // 0x00\n", encoding="utf-8")
    (crt / "int_vector_code_SC5XX.asm").write_text("INT(EMUI, x) // 0x00\n", encoding="utf-8")

    # Expect def21489 bit check passes (vector check fails on tiny stub, which is fine here)
    vectors_rs = (mod.SHARC_SRC / "core" / "vectors.rs").read_text(encoding="utf-8")
    interrupts_rs = (mod.SHARC_SRC / "core" / "interrupts.rs").read_text(encoding="utf-8")
    res = mod.check_cces_pll_and_vectors(tmp_path, vectors_rs, interrupts_rs)
    assert res[0].ok and res[0].name == "audio_clock_def21489_bits"

    (inc / "def21489.h").write_text(
        SAMPLE_DEF21489_H.replace("BIT_7", "BIT_6"),
        encoding="utf-8",
    )
    bad = mod.check_cces_pll_and_vectors(tmp_path, vectors_rs, interrupts_rs)
    assert not bad[0].ok


def test_cli_explicit_missing_exits_2(tmp_path: Path):
    missing = tmp_path / "does-not-exist"
    assert mod.main(["--lle", str(missing)]) == 2
    assert mod.main(["--bank0", str(missing)]) == 2
    assert mod.main(["--cces", str(missing)]) == 2


def test_cli_default_missing_skips_cleanly(monkeypatch, tmp_path: Path, capsys):
    missing = tmp_path / "absent"
    monkeypatch.setattr(mod, "DEFAULT_LLE", missing)
    monkeypatch.setattr(mod, "DEFAULT_BANK0", missing)
    monkeypatch.setattr(mod, "DEFAULT_CCES", missing)
    assert mod.main([]) == 0
    out = capsys.readouterr().out
    assert "SKIP" in out
