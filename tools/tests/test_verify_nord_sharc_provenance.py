"""Unit tests (positive + negative mutation) for `tools/verify_nord_sharc_provenance.py`."""

from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import ns4_dsp_ldr  # noqa: E402
import verify_nord_sharc_provenance as v  # noqa: E402


def _make_ldr_block(kind: int, address: int, count: int, aux: int, payload: bytes = b"") -> bytes:
    tag = kind & 0xFFFF
    hdr = bytearray(struct.pack("<4I", tag, address, count, aux))
    chk = 0
    for i, b in enumerate(hdr):
        if i != 3:
            chk ^= b
    hdr[3] = chk
    return bytes(hdr) + payload


def _make_synthetic_ldr(entry1: int, entry2: int, l2_zeros: list[tuple[int, int]]) -> bytes:
    parts = [_make_ldr_block(ns4_dsp_ldr.SECTION, entry1, 0, 16)]
    for addr, count in l2_zeros:
        parts.append(_make_ldr_block(ns4_dsp_ldr.ZERO, addr, count, 0))
    parts.append(_make_ldr_block(ns4_dsp_ldr.SECTION, entry2, 0, 16))
    parts.append(_make_ldr_block(ns4_dsp_ldr.FINAL, entry2, 0, 0))
    return b"".join(parts)


def _make_synthetic_fx_sram(base: int) -> bytes:
    words = [0] * 0x100
    for k in range(v.FX_REVERB_LINES):
        words[k] = base + v.FX_REVERB_STRIDE * k
    return struct.pack(f"<{len(words)}I", *words)


def _make_synthetic_pno1_sram() -> bytes:
    buf = bytearray(0xE_4000 * 4)
    # ringdma chain heads
    struct.pack_into("<4I", buf, 0xE_31E8 * 4, 1, 0x0A09_6634, 0x0A0E_31A6, 0x40)
    struct.pack_into("<4I", buf, 0xE_35E0 * 4, 1, 0x0A09_67FE, 0x0A0E_359E, 0x40)
    # 4-TCB FIR0 circular chain (matches ringdma heads at 0xE31E8 and 0xE35E0)
    next_tops = (v.FIR_TCB_TOPS[1], v.FIR_TCB_TOPS[2], v.FIR_TCB_TOPS[3], v.FIR_TCB_TOPS[0])
    specs = (
        (0x0A09_6634, 0x0A0E_31A6, 0x0A0E_31A6),
        (0x0A09_6634, 0x0A0E_31A6, 0x0A0E_31A7),
        (0x0A09_67FE, 0x0A0E_359E, 0x0A0E_359E),
        (0x0A09_67FE, 0x0A0E_359E, 0x0A0E_359F),
    )
    for top, nxt, (ci, ob, oi) in zip(v.FIR_TCB_TOPS, next_tops, specs, strict=True):
        base = top - 12
        tcb = [
            0x0A00_0000 | nxt,
            0x172,
            1,
            ci,
            ob,
            0x40,
            2,
            oi,
            0x0A0E_2E08,
            0x32A,
            2,
            0x0A0E_2E08,
            0x3C171,
        ]
        struct.pack_into("<13I", buf, base * 4, *tcb)
    return bytes(buf)


def _make_synthetic_bank0(alias: int = 0x8_0000) -> bytes:
    buf = bytearray(v.EPCHAIN_INIT_OFFSET + 12 + v.EPCHAIN_INIT_WORDS * 4)
    struct.pack_into(
        "<3I",
        buf,
        v.EPCHAIN_INIT_OFFSET,
        v.EPCHAIN_INIT_TYPE,
        v.EPCHAIN_INIT_WORDS,
        v.EPCHAIN_DM_BASE,
    )
    words = [0] * v.EPCHAIN_INIT_WORDS
    for s in range(v.EPCHAIN_SLOTS):
        i0 = s * v.EPCHAIN_TCBS_PER_SLOT
        i1 = i0 + 1
        i2 = i0 + 2
        words[i0 * 6] = (v.EPCHAIN_DM_BASE + i1 * 6 + 5) - alias
        words[i1 * 6] = (v.EPCHAIN_DM_BASE + i2 * 6 + 5) - alias
        words[i2 * 6] = 0
    struct.pack_into(f"<{v.EPCHAIN_INIT_WORDS}I", buf, v.EPCHAIN_INIT_OFFSET + 12, *words)
    return bytes(buf)


def _make_synthetic_boot_log(path: Path, zone_block: int, zone_stride: int, unity: int) -> None:
    lines = []
    for pair in range(v.SY_VOICE_PAIRS):
        for off in (8, 9):
            addr = zone_block + zone_stride * pair + off
            lines.append(json.dumps({"chip": "SY", "core": 0, "dm": hex(addr), "w2": hex(unity)}))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def test_parsers_read_real_rust_sources() -> None:
    sdram = v.parse_sdram_consts((v.SHARC_SRC / "core" / "sdram.rs").read_text(encoding="utf-8"))
    assert sdram == {"BASE": 0x0800_0000, "WORDS": 0x4_0000, "LOADER_BASE": 0x2000_0000}

    ring = v.parse_ringdma_consts(
        (v.SHARC_SRC / "core" / "periph" / "ringdma.rs").read_text(encoding="utf-8")
    )
    assert ring["CHAINS"] == [0xE_31E8, 0xE_35E0]
    assert ring["DMA_BASE"] == 0x0A00_0000

    fir = v.parse_fir_accel_consts(
        (v.SHARC_SRC / "core" / "periph" / "fir_accel.rs").read_text(encoding="utf-8")
    )
    assert fir["DMA_BASE"] == 0x0A00_0000
    assert fir["TCB_WORDS"] == 13

    ep = v.parse_epchain_consts(
        (v.SHARC_SRC / "core" / "periph" / "epchain.rs").read_text(encoding="utf-8")
    )
    assert ep == {"ADDR_MASK": 0x7_FFFF, "TCB_ALIAS": 0x8_0000}

    pcm = v.parse_pcm_feed_consts(
        (v.SHARC_SRC / "runner" / "pcm_feed.rs").read_text(encoding="utf-8")
    )
    assert pcm == {"ZONE_BLOCK": 0x9_219E, "ZONE_STRIDE": 22, "UNITY_WORD": 0x3D4C_CCCD}

    entries = v.parse_preset_entries(
        (v.SHARC_SRC / "runner" / "live_presets.rs").read_text(encoding="utf-8"),
        (v.SHARC_SRC / "runner" / "fx_run.rs").read_text(encoding="utf-8"),
    )
    assert entries == {
        "pno_preset": 0x12_1007,
        "org_preset": 0x12_5C88,
        "org1_preset": 0x12_5C88,
        "FX1": 0x12_11E3,
        "FX2": 0x12_11E3,
    }


def test_sdram_positive_and_mutation() -> None:
    consts = {"BASE": 0x0800_0000, "WORDS": 0x4_0000, "LOADER_BASE": 0x2000_0000}
    ldrs = {
        "FX": _make_synthetic_ldr(
            0x12_11E3,
            0x12_11E3,
            [(v.FX_CORE1_L2_ADDR, v.FX_L2_ZERO_BYTES), (v.FX_CORE2_L2_ADDR, v.FX_L2_ZERO_BYTES)],
        ),
        "PNO": _make_synthetic_ldr(0x12_1007, 0x12_5C88, [(0x2000_8000, 16)]),
        "ORG": _make_synthetic_ldr(0x12_5C88, 0x12_5C88, [(0x2008_0000, 16)]),
    }
    fx_srams = {
        1: _make_synthetic_fx_sram(v.FX_CORE1_REVERB_BASE),
        2: _make_synthetic_fx_sram(v.FX_CORE2_REVERB_BASE),
    }
    assert all(r.ok for r in v.verify_sdram(consts, ldrs, fx_srams))

    # Mutation: shift BASE by 1 word -> mapping check must fail
    bad_base = {**consts, "BASE": 0x0800_0001}
    assert not all(r.ok for r in v.verify_sdram(bad_base, ldrs, fx_srams))

    # Mutation: shrink WORDS -> L2 bounds check must fail
    bad_words = {**consts, "WORDS": 0x1_0000}
    assert not all(r.ok for r in v.verify_sdram(bad_words, ldrs, fx_srams))


def test_ringdma_positive_and_mutation() -> None:
    pno1 = _make_synthetic_pno1_sram()
    consts = {"CHAINS": [0xE_31E8, 0xE_35E0], "DMA_BASE": 0x0A00_0000}
    assert all(r.ok for r in v.verify_ringdma(consts, pno1))

    # Mutation: wrong DMA_BASE
    assert not all(r.ok for r in v.verify_ringdma({**consts, "DMA_BASE": 0x0B00_0000}, pno1))
    # Mutation: wrong chain head
    assert not all(r.ok for r in v.verify_ringdma({**consts, "CHAINS": [0xE_31E9, 0xE_35E0]}, pno1))


def test_fir_accel_positive_and_mutation() -> None:
    pno1 = _make_synthetic_pno1_sram()
    consts = {
        "DMA_BASE": 0x0A00_0000,
        "DMA_TAG_MASK": 0xFF00_0000,
        "DMA_WORD_MASK": 0x00FF_FFFF,
        "TCB_WORDS": 13,
    }
    assert all(r.ok for r in v.verify_fir_accel(consts, pno1))

    # Mutation: wrong DMA_BASE
    assert not all(r.ok for r in v.verify_fir_accel({**consts, "DMA_BASE": 0x0800_0000}, pno1))
    # Mutation: corrupt one chain link
    bad = bytearray(pno1)
    struct.pack_into("<I", bad, (v.FIR_TCB_TOPS[0] - 12) * 4, 0x0A0E_9999)
    assert not all(r.ok for r in v.verify_fir_accel(consts, bytes(bad)))


def test_epchain_positive_and_mutation() -> None:
    bank0 = _make_synthetic_bank0(0x8_0000)
    consts = {"ADDR_MASK": 0x7_FFFF, "TCB_ALIAS": 0x8_0000}
    assert all(r.ok for r in v.verify_epchain(consts, bank0))

    # Mutation: wrong TCB_ALIAS
    assert not all(r.ok for r in v.verify_epchain({**consts, "TCB_ALIAS": 0x4_0000}, bank0))
    # Mutation: corrupt record word count
    bad = bytearray(bank0)
    struct.pack_into("<I", bad, v.EPCHAIN_INIT_OFFSET + 4, 1200)
    assert not all(r.ok for r in v.verify_epchain(consts, bytes(bad)))


def test_pcm_feed_positive_and_mutation(tmp_path: Path) -> None:
    bl = tmp_path / "boot_log.jsonl"
    consts = {"ZONE_BLOCK": 0x9_219E, "ZONE_STRIDE": 22, "UNITY_WORD": 0x3D4C_CCCD}
    _make_synthetic_boot_log(bl, 0x9_219E, 22, 0x3D4C_CCCD)
    assert all(r.ok for r in v.verify_pcm_feed(consts, bl))

    # Mutation: wrong UNITY_WORD
    assert not all(r.ok for r in v.verify_pcm_feed({**consts, "UNITY_WORD": 0x3F80_0000}, bl))
    # Mutation: wrong ZONE_STRIDE
    assert not all(r.ok for r in v.verify_pcm_feed({**consts, "ZONE_STRIDE": 20}, bl))


def test_preset_entries_positive_and_mutation() -> None:
    ldrs = {
        "FX": _make_synthetic_ldr(0x12_11E3, 0x12_11E3, []),
        "PNO": _make_synthetic_ldr(0x12_1007, 0x12_5C88, []),
        "ORG": _make_synthetic_ldr(0x12_5C88, 0x12_5C88, []),
    }
    entries = {
        "pno_preset": 0x12_1007,
        "org_preset": 0x12_5C88,
        "org1_preset": 0x12_5C88,
        "FX1": 0x12_11E3,
        "FX2": 0x12_11E3,
    }
    assert all(r.ok for r in v.verify_preset_entries(entries, ldrs))

    # Mutation: shift PNO core 1 entry
    bad = {**entries, "pno_preset": 0x12_1008}
    assert not all(r.ok for r in v.verify_preset_entries(bad, ldrs))


def test_cli_missing_explicit_fails(tmp_path: Path) -> None:
    rc = v.main(["--lle-dir", str(tmp_path / "does_not_exist")])
    assert rc != 0


def test_cli_missing_default_skips(monkeypatch, tmp_path: Path, capsys) -> None:
    monkeypatch.setattr(v, "DEFAULT_LLE_DIR", tmp_path / "absent_lle")
    rc = v.main([])
    assert rc == 0
    assert "SKIP:" in capsys.readouterr().out
