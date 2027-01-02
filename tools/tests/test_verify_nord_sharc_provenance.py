"""Tests for `tools/verify_nord_sharc_provenance.py`.

Every fixture uses made-up values, addresses and layouts, not those of any firmware (D20).
"""

from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import ns4_dsp_ldr  # noqa: E402
import testskip  # noqa: E402
import verify_nord_sharc_provenance as v  # noqa: E402

TAG = 0x4200_0000


def _block(kind: int, address: int, count: int) -> bytes:
    hdr = bytearray(struct.pack("<4I", kind, address, count, 0))
    hdr[3] = ns4_dsp_ldr.header_checksum(bytes(hdr))
    return bytes(hdr)


def _ldr(entry1: int, entry2: int, fill1: tuple[int, int], fill2: tuple[int, int]) -> bytes:
    return b"".join(
        [
            _block(ns4_dsp_ldr.SECTION, entry1, 0),
            _block(ns4_dsp_ldr.ZERO, *fill1),
            _block(ns4_dsp_ldr.SECTION, entry2, 0),
            _block(ns4_dsp_ldr.ZERO, *fill2),
            _block(ns4_dsp_ldr.FINAL, entry2, 0),
        ]
    )


def _all_ok(results: list) -> bool:
    return bool(results) and all(r.ok for r in results)


def _src(*parts: str) -> str:
    return v.SHARC_SRC.joinpath(*parts).read_text(encoding="utf-8")


def test_parsers_read_the_doc_claims_of_the_rust_sources() -> None:
    assert v.parse_sdram(_src("core", "sdram.rs"))["count"] > 0
    assert len(v.parse_ringdma(_src("core", "periph", "ringdma.rs"))["records"]) == 2
    assert v.parse_fir_accel(_src("core", "periph", "fir_accel.rs"))["tcbs"] > 0
    assert v.parse_epchain(_src("core", "periph", "epchain.rs"))["slots"] > 0
    assert v.parse_pcm_feed(_src("runner", "pcm_feed.rs"))["pairs"] > 0
    entries = v.parse_preset_entries(_src("runner", "live_presets.rs"), _src("runner", "fx_run.rs"))
    assert set(entries) >= {"pno_preset", "org_preset", "FX1", "pno_core2_doc"}


def test_doc_text_joins_wrapped_comment_lines() -> None:
    assert v.doc_text("//! a\n//!   b\n/// c\nlet d = 1; // e\n") == "a b c"


SDRAM = {
    "BASE": 0x100,
    "LOADER_BASE": 0x9000,
    "bytes": 2 * 8 * 4,
    "lines": 2,
    "words": 8,
    "word_bytes": 4,
    "zero1": 0x9000 + 4 * 0x10,
    "zero2": 0x9000 + 4 * 0x40,
    "ptr1": 0x110,
    "stride1": 8,
    "ptr2": 0x140,
    "stride2": 8,
    "count": 2,
}


def test_sdram_positive_and_mutations() -> None:
    ldr = _ldr(1, 2, (SDRAM["zero1"], 64), (SDRAM["zero2"], 64))
    srams = {1: struct.pack("<2I", 0x110, 0x118), 2: struct.pack("<2I", 0x140, 0x148)}
    assert _all_ok(v.verify_sdram(SDRAM, ldr, srams))
    for key, value in SDRAM.items():
        assert not _all_ok(v.verify_sdram({**SDRAM, key: value + 1}, ldr, srams)), key
    swapped = _ldr(1, 2, (SDRAM["zero2"], 64), (SDRAM["zero1"], 64))
    assert not _all_ok(v.verify_sdram(SDRAM, swapped, srams))


RING = {
    "CHAINS": [0x10, 0x20],
    "DMA_BASE": TAG,
    "records": [(3, TAG | 5, TAG | 6, 9), (3, TAG | 7, TAG | 8, 9)],
}


def test_ringdma_positive_and_mutations() -> None:
    sram = bytearray(0x100)
    for head, rec in zip(RING["CHAINS"], RING["records"], strict=True):
        struct.pack_into("<4I", sram, head * 4, *rec)
    assert _all_ok(v.verify_ringdma(RING, bytes(sram)))
    for bad in (
        {"DMA_BASE": TAG + 0x0100_0000},
        {"DMA_BASE": TAG + 4},
        {"CHAINS": [0x11, 0x20]},
        {"records": [RING["records"][1], RING["records"][0]]},
    ):
        assert not _all_ok(v.verify_ringdma({**RING, **bad}, bytes(sram))), bad


ORDER = ["IM", "CTL2", "CP", "CC", "CM", "CI", "OB", "OL", "OM", "OI", "IB", "IL", "II"]
FIR = {
    "order": ORDER,
    "head": TAG | 0x20,
    "tcbs": 3,
    "CC": 11,
    "OL": 5,
    "IL": 23,
    "taps": 11,
    "window": 3,
    "DMA_BASE": TAG,
    "DMA_TAG_MASK": 0xFF00_0000,
    "DMA_WORD_MASK": 0x00FF_FFFF,
    "TCB_WORDS": 13,
}


def _fir_sram() -> bytes:
    sram = bytearray(0x400)
    tops = (0x20, 0x40, 0x60)
    for top, nxt in zip(tops, tops[1:] + tops[:1], strict=True):
        words = {name: TAG | 1 for name in ("CP", "CI", "OB", "OI", "IB", "II")}
        words.update(CP=TAG | nxt, CC=11, OL=5, IL=23, CM=1, OM=1, IM=1)
        words["CTL2"] = (11 - 1) | ((3 - 1) << 14)
        struct.pack_into("<13I", sram, (top - 12) * 4, *[words[n] for n in ORDER])
    return bytes(sram)


def test_fir_accel_positive_and_mutations() -> None:
    sram = _fir_sram()
    assert _all_ok(v.verify_fir_accel(FIR, sram))
    swapped = [{"CC": "OL", "OL": "CC"}.get(n, n) for n in ORDER]
    bad_values = {k: FIR[k] + 1 for k in ("head", "tcbs", "CC", "OL", "IL", "taps", "window")}
    for key, value in {**bad_values, "order": swapped, "DMA_BASE": 0}.items():
        assert not _all_ok(v.verify_fir_accel({**FIR, key: value}, sram)), key


EP = {
    "slots": 3,
    "tcbs": 2,
    "slot_words": 8,
    "dm_base": 0x5000,
    "address": v.LOAD_BASE + 0x40,
    "type": 9,
    "nwords": 24,
    "order": ["CP", "A", "II", "B"],
    "alias": 0x1000,
    "links": 3,
    "total": 6,
    "ADDR_MASK": 0xFFFF,
    "TCB_ALIAS": 0x1000,
}


def _ep_bank0() -> bytes:
    words = [0] * 24
    for slot in range(3):
        words[slot * 8] = 0x5000 + (slot * 2 + 1) * 4 + 2 - 0x1000
    return bytes(0x40) + struct.pack("<3I24I", 9, 24, 0x5000, *words)


def test_epchain_positive_and_mutations() -> None:
    bank0 = _ep_bank0()
    assert _all_ok(v.verify_epchain(EP, bank0))
    for key in (k for k in EP if k not in ("order", "ADDR_MASK")):
        assert not _all_ok(v.verify_epchain({**EP, key: EP[key] + 1}, bank0)), key


PCM = {
    "offsets": (2, 3),
    "pairs": 4,
    "unity": 1.5,
    "ZONE_BLOCK": 0x700,
    "ZONE_STRIDE": 9,
    "UNITY_WORD": struct.unpack("<I", struct.pack("<f", 1.5))[0],
}


def test_pcm_feed_positive_and_mutations(tmp_path: Path) -> None:
    log = tmp_path / "boot_log.jsonl"
    lines = [
        json.dumps({"chip": "SY", "dm": hex(0x700 + 9 * p + o), "w2": hex(PCM["UNITY_WORD"])})
        for p in range(4)
        for o in (2, 3)
    ]
    log.write_text("\n".join(lines) + "\n", encoding="utf-8")
    assert _all_ok(v.verify_pcm_feed(PCM, log))
    for key in ("pairs", "ZONE_BLOCK", "ZONE_STRIDE", "UNITY_WORD", "unity"):
        assert not _all_ok(v.verify_pcm_feed({**PCM, key: PCM[key] + 1}, log)), key
    assert not _all_ok(v.verify_pcm_feed({**PCM, "offsets": (2, 4)}, log))


def test_preset_entries_positive_and_mutations() -> None:
    fill = (0x10, 4)
    ldrs = {
        "FX": _ldr(0x11, 0x11, fill, fill),
        "PNO": _ldr(0x22, 0x33, fill, fill),
        "ORG": _ldr(0x33, 0x33, fill, fill),
    }
    entries = {
        "FX1": 0x11,
        "FX2": 0x11,
        "pno_preset": 0x22,
        "org_preset": 0x33,
        "org1_preset": 0x33,
        "pno_core2_doc": 0x33,
    }
    assert _all_ok(v.verify_preset_entries(entries, ldrs))
    for key in entries:
        assert not _all_ok(v.verify_preset_entries({**entries, key: 0x44}, ldrs)), key


def test_default_paths_follow_ns4_lle_dir(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.delenv("NS4_LLE_DIR", raising=False)
    assert all(p.is_relative_to(v.ROOT / "target") for p in v.default_paths())
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path))
    assert v.default_paths() == (tmp_path / "arm" / "bank0_CODE.bin", tmp_path / "boot_log.jsonl")


def test_cli_missing_explicit_fails(tmp_path: Path) -> None:
    assert v.main(["--bank0", str(tmp_path / "absent")]) == 2


def test_cli_missing_default_skips_unless_images_are_required(
    monkeypatch, tmp_path: Path, capsys
) -> None:
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path / "absent"))
    monkeypatch.delenv("NS4_REQUIRE_IMAGES", raising=False)
    assert v.main([]) == 0
    assert "SKIP:" in capsys.readouterr().out
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert v.main([]) == 2


def test_the_claims_hold_on_the_local_firmware() -> None:
    missing = [p for p in v.default_paths() if not p.is_file()]
    if missing:
        testskip.skip(f"local firmware data absent: {missing[0]}")
    assert v.main([]) == 0
