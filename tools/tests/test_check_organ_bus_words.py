"""Tests for tools/check_organ_bus_words.py."""

from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_organ_bus_words as mod


def _write_synthetic_lle(
    tmp_path: Path, *, override_b2fff: int = mod.ORGAN_SECOND_GAIN_WORD
) -> Path:
    lle = tmp_path / "lle166"
    (lle / "FX").mkdir(parents=True)
    (lle / "PNO").mkdir(parents=True)

    # Synthetic sparse SRAM images covering the queried DM word indices.
    fx_sram = bytearray((0xB651A + 1) * 4)
    struct.pack_into("<I", fx_sram, 0xB651A * 4, mod.FX_MASTER_GAIN_WORD)
    (lle / "FX" / "core1_sram.bin").write_bytes(fx_sram)

    pno_sram = bytearray((0xB44CD + 1) * 4)
    for dm in (0xB2FF0, 0xB2FFF):
        struct.pack_into("<I", pno_sram, dm * 4, mod.GAIN_1_0)
    struct.pack_into("<I", pno_sram, 0xB44CD * 4, 0)
    (lle / "PNO" / "core1_sram.bin").write_bytes(pno_sram)

    lines = []
    for _, chip, core, dm, phase, expected, _ in mod.BOOT_TARGETS:
        word = override_b2fff if (dm == 0xB2FFF and phase == "settle 3") else expected
        lines.append(
            json.dumps(
                {
                    "phase": phase,
                    "chip": chip,
                    "core": core,
                    "dm": f"0x{dm:x}",
                    "w2": f"0x{word:08x}",
                }
            )
        )
    (lle / "boot_log.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return lle


def test_collect_and_roundtrip_csv(tmp_path: Path) -> None:
    lle = _write_synthetic_lle(tmp_path)
    out_csv = tmp_path / "organ-bus-words.csv"
    rc = mod.main(["--lle-dir", str(lle), "--csv", str(out_csv), "--write-csv"])
    assert rc == 0
    rows = mod.read_csv(out_csv)
    assert len(rows) > len(mod.BOOT_TARGETS) + len(mod.SRAM_TARGETS)
    assert all(r["match"] == "true" for r in rows)


def test_mismatch_returns_nonzero(tmp_path: Path) -> None:
    lle = _write_synthetic_lle(tmp_path, override_b2fff=mod.GAIN_1_0)
    out_csv = tmp_path / "organ-bus-words.csv"
    rc = mod.main(["--lle-dir", str(lle), "--csv", str(out_csv), "--write-csv"])
    assert rc == 1
    rows = mod.read_csv(out_csv)
    bad = [r for r in rows if r["match"] != "true"]
    assert len(bad) == 1
    assert bad[0]["dm_addr"] == "0xB2FFF"
    assert bad[0]["phase"] == "settle 3"


def test_committed_csv_all_match() -> None:
    rows = mod.read_csv(mod.DEFAULT_CSV)
    assert rows, "docs/research/data/organ-bus-words.csv must not be empty"
    assert all(r["match"] == "true" for r in rows)
    by_key = {(r["symbol"], r["dm_addr"], r["phase"]): r for r in rows}
    assert by_key[("ORGAN_SECOND_GAIN_WORD", "0xB2FFF", "settle 3")]["observed_hex"] == "0x3FA66666"
    assert (
        by_key[("ORGAN_SECOND_GAIN_WORD_MUTED", "0xB2FF0", "boot")]["observed_hex"] == "0xBD851EB8"
    )
    assert (
        by_key[("ORGAN_CHAIN_GAIN_WORD_MUTED", "0xB2ECF", "boot")]["observed_hex"] == "0xBDA3D70B"
    )
    assert by_key[("SWELL_DEFAULT", "0xB44CD", "boot")]["observed_hex"] == "0x3F1EB100"
    assert by_key[("FX_MASTER_GAIN_WORD", "0xB651A", "image")]["observed_hex"] == "0x3E3F1412"
