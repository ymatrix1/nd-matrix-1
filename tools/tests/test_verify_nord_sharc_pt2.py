"""Tests for `tools/verify_nord_sharc_pt2.py`.

Every fixture uses made-up values, addresses and layouts, not those of any firmware (D20).
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import testskip  # noqa: E402
import verify_nord_sharc_pt2 as mod  # noqa: E402


def _src(*parts: str) -> str:
    return mod.SHARC_SRC.joinpath(*parts).read_text(encoding="utf-8")


def test_parsers_read_the_doc_claims_of_the_rust_sources() -> None:
    assert mod.parse_voice(_src("runner", "audio_bus_voice.rs"))["slots"] > 0
    assert mod.parse_smp(_src("runner", "live_smp.rs"))["UNIT_WORDS_at"] > 0
    assert mod.parse_pcm(_src("bin", "sharc_ref", "pcm_ring.rs"))["RING_FRAMES"] > 0


def test_item_doc_takes_only_the_block_above_the_constant() -> None:
    source = "/// a\nconst A: u32 = 1;\n/// b\n///  c\npub const B: u32 = 2;\n"
    assert mod.item_doc(source, "B") == "b c"


VOICE = {
    "table": 0x10,
    "slots": 3,
    "slot_words": 7,
    "record": 5,
    "VOICE_BASE": 0x500,
    "VOICE_STRIDE": 0x20,
    "BUS_BASE": 0x900,
}


def _voice_sram() -> bytes:
    sram = bytearray(0x200)
    for c in range(VOICE["slots"]):
        base = 0x500 + c * 0x20
        struct.pack_into("<6I", sram, 4 * (0x10 + c * 7), base + 5, 0, 0x900, 0x900, base, base)
    return bytes(sram)


def test_voice_table_positive_and_mutations() -> None:
    srams = {"a": _voice_sram()}
    assert mod.check_voice_table(VOICE, srams).ok
    for key in VOICE:
        assert not mod.check_voice_table({**VOICE, key: VOICE[key] + 1}, srams).ok, key
    assert not mod.check_voice_table({**VOICE, "slots": 2}, srams).ok
    assert not mod.check_voice_table(VOICE, {}).ok


def _put(sram: bytearray, off: int, value: int) -> None:
    struct.pack_into("<HH", sram, off, value >> 16, value & 0xFFFF)


SMP = {
    "RING_POINTER": 0x1234,
    "RING_POINTER_at": 0x10,
    "RING_HALVES": 0x5678,
    "RING_HALVES_at": 0x20,
    "UNIT_WORDS": 9,
    "UNIT_WORDS_at": 0x30,
}


def test_smp_ring_positive_and_mutations() -> None:
    sram = bytearray(0x40)
    for name in ("RING_POINTER", "RING_HALVES", "UNIT_WORDS"):
        _put(sram, SMP[f"{name}_at"], SMP[name])
    assert mod.check_smp_ring(SMP, bytes(sram)).ok
    for key in SMP:
        assert not mod.check_smp_ring({**SMP, key: SMP[key] + 2}, bytes(sram)).ok, key


# A made-up ring of 16 frames with the read position 1.5 frames before its start.
PCM = {
    "phase_at": 0x10,
    "phase": 29 << 24,
    "frame": 14.5,
    "back": -1.5,
    "modulus": 16,
    "pointer": 0x4321,
    "pointer_at": 0x20,
    "RING_FRAMES": 16,
}


def test_pcm_ring_positive_and_mutations() -> None:
    sram = bytearray(0x40)
    _put(sram, 0x10, PCM["phase"])
    _put(sram, 0x20, PCM["pointer"])
    assert mod.check_pcm_ring(PCM, bytes(sram)).ok
    for key in PCM:
        assert not mod.check_pcm_ring({**PCM, key: PCM[key] + 2}, bytes(sram)).ok, key


def test_default_input_follows_ns4_lle_dir(monkeypatch, tmp_path: Path) -> None:
    monkeypatch.delenv("NS4_LLE_DIR", raising=False)
    assert mod.default_bank0().is_relative_to(mod.ROOT / "target")
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path))
    assert mod.default_bank0() == tmp_path / "arm" / "bank0_CODE.bin"


def test_cli_missing_explicit_fails(tmp_path: Path) -> None:
    assert mod.main(["--bank0", str(tmp_path / "absent")]) == 2


def test_cli_missing_default_skips_unless_images_are_required(
    monkeypatch, tmp_path: Path, capsys
) -> None:
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path / "absent"))
    monkeypatch.delenv("NS4_REQUIRE_IMAGES", raising=False)
    assert mod.main([]) == 0
    assert "SKIP" in capsys.readouterr().out
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert mod.main([]) == 2


def test_the_claims_hold_on_the_local_firmware() -> None:
    if not mod.default_bank0().is_file():
        testskip.skip(f"local firmware data absent: {mod.default_bank0()}")
    assert mod.main([]) == 0
