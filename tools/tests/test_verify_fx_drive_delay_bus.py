"""Unit tests for `tools/verify_fx_drive_delay_bus.py`."""

from __future__ import annotations

import json
import struct
from pathlib import Path

import testskip
import verify_fx_drive_delay_bus as mod


def _write_synthetic_lle(root: Path) -> Path:
    (root / "FX").mkdir(parents=True)
    (root / "PNO").mkdir(parents=True)

    lines: list[str] = []
    for dm, (_label, word, _val) in mod.FX1_BOOT_WORDS.items():
        lines.append(
            json.dumps(
                {
                    "phase": "boot",
                    "chip": "FX",
                    "core": 1,
                    "dm": f"{dm:#x}",
                    "w2": f"{word:#010x}",
                    "pc": "0xc022e3e8",
                }
            )
        )
    for dm, (_label, word, _val) in mod.PNO1_BOOT_WORDS.items():
        lines.append(
            json.dumps(
                {
                    "phase": "boot",
                    "chip": "PNO",
                    "core": 1,
                    "dm": f"{dm:#x}",
                    "w2": f"{word:#010x}",
                    "pc": "0xc022e3e8",
                }
            )
        )
    for (chip, core, pc), count in mod.CLEAN_DRIVE_EXPECTED_COUNTS.items():
        for i in range(count):
            lines.append(
                json.dumps(
                    {
                        "phase": "boot",
                        "chip": chip,
                        "core": core,
                        "dm": f"{0xC1AA0 + i:#x}",
                        "w2": f"{pc:#010x}",
                        "pc": f"{mod.CLEAN_DRIVE_INSTALL_PC:#010x}",
                    }
                )
            )
    (root / "boot_log.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")

    sram_len = max(
        (mod.FX_MASTER_DM_ADDR + 1) * 4,
        2 * max(mod.CLEAN_DRIVE_PCS.values()) + mod.CLEAN_DRIVE_MIN_PREFIX + 16,
    )
    fx1 = bytearray(sram_len)
    fx2 = bytearray(sram_len)
    pno1 = bytearray(sram_len)
    struct.pack_into("<I", fx1, mod.FX_MASTER_DM_ADDR * 4, mod.FX_MASTER_GAIN_WORD)
    pattern = bytes((i * 37 + 11) & 0xFF for i in range(mod.CLEAN_DRIVE_MIN_PREFIX))
    fx1[2 * mod.CLEAN_DRIVE_PCS["fx1"] : 2 * mod.CLEAN_DRIVE_PCS["fx1"] + len(pattern)] = pattern
    fx2[2 * mod.CLEAN_DRIVE_PCS["fx2"] : 2 * mod.CLEAN_DRIVE_PCS["fx2"] + len(pattern)] = pattern
    pno1[2 * mod.CLEAN_DRIVE_PCS["pno1"] : 2 * mod.CLEAN_DRIVE_PCS["pno1"] + len(pattern)] = pattern
    (root / "FX" / "core1_sram.bin").write_bytes(fx1)
    (root / "FX" / "core2_sram.bin").write_bytes(fx2)
    (root / "PNO" / "core1_sram.bin").write_bytes(pno1)
    return root


def test_verify_all_passes_on_synthetic_fixture(tmp_path: Path) -> None:
    lle_dir = _write_synthetic_lle(tmp_path)
    results = mod.verify_all(lle_dir)
    assert results
    assert all(r["ok"] for r in results), [r for r in results if not r["ok"]]
    assert mod.main(["--lle-dir", str(lle_dir)]) == 0


def test_verify_detects_mismatched_delay_word_and_prefix(tmp_path: Path) -> None:
    lle_dir = _write_synthetic_lle(tmp_path)
    fx1_path = lle_dir / "FX" / "core1_sram.bin"
    fx1 = bytearray(fx1_path.read_bytes())
    # Corrupt master gain word and shorten clean-drive identical prefix
    struct.pack_into("<I", fx1, mod.FX_MASTER_DM_ADDR * 4, 0x3F800000)
    fx1[2 * mod.CLEAN_DRIVE_PCS["fx1"] + 100] ^= 0xFF
    fx1_path.write_bytes(fx1)

    results = {r["check"]: r for r in mod.verify_sram(lle_dir)}
    assert not results["fx1_sram:master_gain_word"]["ok"]
    assert not results["sram:clean_drive_identical_prefix"]["ok"]
    assert results["sram:clean_drive_identical_prefix"]["got"] == 100
    assert mod.main(["--lle-dir", str(lle_dir)]) == 1


def test_verify_all_against_local_lle166_if_present() -> None:
    lle_dir = mod.resolve_lle_dir(None)
    if lle_dir is None:
        testskip.skip("needs the local .reference/lle166 files")
    results = mod.verify_all(lle_dir)
    assert all(r["ok"] for r in results), [r for r in results if not r["ok"]]


def test_expected_words_follow_the_rust_constants() -> None:
    assert mod.parse_const("const A: f32 = 3.25;", "A") == "3.25"
    assert mod.parse_const("pub const B: u32 = 0x3E3F_1412;", "B") == "0x3E3F1412"
    words = mod.rust_words()
    assert mod.FX1_BOOT_WORDS[0xC27EA][1] == words["SYNTH_POST_DELAY_WORD"]
    assert mod.FX1_BOOT_WORDS[0xC27CC][1] == words["PIANO_POST_DELAY_WORD"]
    assert mod.PNO1_BOOT_WORDS[0xB2FF0][2] == mod.f32_from_u32(words["ORGAN_SECOND_GAIN_WORD"])
    assert mod.FX_MASTER_GAIN_WORD == words["FX_MASTER_GAIN_WORD"]
