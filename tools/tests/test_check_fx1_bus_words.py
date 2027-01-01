"""Tests for tools/check_fx1_bus_words.py."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import check_fx1_bus_words as mod  # noqa: E402


def _boot_line(chip: str, core: int, dm: int, bits: int) -> str:
    return json.dumps({"chip": chip, "core": core, "dm": hex(dm), "w2": hex(bits)})


def test_committed_csv_is_valid():
    rows = mod.load_csv()
    assert mod.check_csv(rows) == []
    assert rows[0]["bits_hex"] == "0x3f91eb85"
    assert rows[2]["bits_hex"] == "0x3e800000"
    assert rows[5]["bits_hex"] == "0x40200000"
    assert rows[7]["bits_hex"] == "0x40500000"


def test_extract_and_check_boot_log_exact():
    rows = mod.load_csv()
    lines = []
    for rec, row in sorted(rows.items()):
        bits = int(row["bits_hex"], 16)
        # Earlier write overwritten by final write
        lines.append(_boot_line("FX", 1, int(row["dm_left"], 16), mod.f32_bits(0.5)))
        # Noise on other chip/core/word ignored
        lines.append(_boot_line("PNO", 1, int(row["dm_left"], 16), mod.f32_bits(9.0)))
        lines.append(_boot_line("FX", 2, int(row["dm_left"], 16), mod.f32_bits(1.0)))
        lines.append(_boot_line("FX", 1, int(row["dm_left"], 16), bits))
        lines.append(_boot_line("FX", 1, int(row["dm_right"], 16), bits))
    found = mod.extract_boot_log_words(lines)
    assert mod.check_boot_log(rows, found) == []


def test_check_boot_log_catches_mismatch_and_missing():
    rows = mod.load_csv()
    found = {}
    for rec, row in sorted(rows.items()):
        bits = int(row["bits_hex"], 16)
        if rec == 2:
            found[(rec, 1)] = mod.f32_bits(0.5)
            found[(rec, 2)] = bits
        elif rec != 7:
            found[(rec, 1)] = bits
            found[(rec, 2)] = bits
    errors = mod.check_boot_log(rows, found)
    assert any("record 2 (left)" in e for e in errors)
    assert any("record 7 (left)" in e for e in errors)
    assert any("record 7 (right)" in e for e in errors)
