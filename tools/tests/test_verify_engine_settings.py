"""Tests for tools/verify_engine_settings.py."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import verify_engine_settings as ves


def _fake_image(tables: dict[int, tuple[str, ...]], base: int = 0) -> bytes:
    """Build a minimal synthetic buffer with pointer tables and NUL-terminated strings."""
    size = max(off + 4 * len(items) for off, items in tables.items()) + 1024
    buf = bytearray(size)
    str_at = size - 1024
    for off, items in tables.items():
        for i, text in enumerate(items):
            raw = text.encode("latin1") + b"\x00"
            buf[str_at : str_at + len(raw)] = raw
            struct.pack_into("<I", buf, off + 4 * i, base + str_at)
            str_at += len(raw)
    return bytes(buf)


def test_committed_arm_edit_params_csv_matches() -> None:
    assert ves.check_csv() == []


def test_check_csv_detects_mismatch(tmp_path: Path) -> None:
    csv_path = tmp_path / "params.csv"
    header = "index,id,domain,name,min,max,default,w70;w74;w78\n"
    row = "1,0x1,0x8,Edt_Sys_kLeslieBalance,0,4,3,1;3;0\n"
    csv_path.write_text(header + row, encoding="utf-8")
    errors = ves.check_csv(csv_path)
    assert any("Edt_Sys_kLeslieBalance" in e for e in errors)
    assert any("csv missing" in e for e in errors)


def test_check_tables_accepts_matching_synthetic_image() -> None:
    tables = {off: items for _name, off, items in ves.EXPECTED_TABLES}
    data = _fake_image(tables, base=ves.LOAD_BASE)
    assert ves.check_tables(data) == []


def test_check_tables_detects_swapped_balance_order() -> None:
    tables = {off: items for _name, off, items in ves.EXPECTED_TABLES}
    tables[0x2C2D9C] = ("30/70", "40/60", "50/50", "60/40", "70/30")
    data = _fake_image(tables, base=ves.LOAD_BASE)
    errors = ves.check_tables(data)
    assert len(errors) == 1
    assert "RotaryBalance" in errors[0]


def test_check_tables_handles_short_image() -> None:
    errors = ves.check_tables(b"\x00" * 16)
    assert len(errors) == len(ves.EXPECTED_TABLES)


def test_check_rust_passes_and_detects_changed_sources() -> None:
    settings = ves.SETTINGS_RS.read_text(encoding="utf-8")
    routing = ves.ROUTING_RS.read_text(encoding="utf-8")
    assert ves.check_rust(settings, routing) == []

    mutations = (
        ("settings", "70 - 10 * file.rotary_balance", "30 + 10 * file.rotary_balance"),
        ("settings", "_ => TonewheelMode::Vintage2", "_ => TonewheelMode::Clean"),
        ("routing", "bus_outputs: [0, 1, 4, 5],", "bus_outputs: [3, 3, 3, 3],"),
    )
    for which, old, new in mutations:
        src = {"settings": settings, "routing": routing}
        assert old in src[which]
        src[which] = src[which].replace(old, new)
        try:
            errors = ves.check_rust(src["settings"], src["routing"])
        except ValueError:
            continue
        assert errors, new
