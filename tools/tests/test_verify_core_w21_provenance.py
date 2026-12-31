"""Unit tests for ``tools/verify_core_w21_provenance.py``."""

from __future__ import annotations

from pathlib import Path

import pytest
import verify_core_w21_provenance as w21


def _synthetic_bank0_from_rs(amp_eq_path: Path = w21.AMP_EQ_RS) -> bytes:
    """Build a minimal synthetic buffer with the names placed at the parsed offsets."""
    name_a, off_a, name_b, off_b, table_start = w21.parse_amp_eq_filter_name_offsets(amp_eq_path)
    size = max(off_a + len(name_a) + 1, off_b + len(name_b) + 1, table_start + 16)
    buf = bytearray(size)
    for name, off in ((name_a, off_a), (name_b, off_b)):
        raw = name.encode("ascii") + b"\x00"
        buf[off : off + len(raw)] = raw
    return bytes(buf)


def test_parse_amp_eq_offsets_from_source() -> None:
    name_a, off_a, name_b, off_b, table_start = w21.parse_amp_eq_filter_name_offsets()
    assert name_a == "LP24"
    assert name_b == "HP24"
    assert off_a > table_start
    assert off_b > off_a


def test_verify_passes_on_matching_synthetic_image() -> None:
    buf = _synthetic_bank0_from_rs()
    assert w21.verify_amp_eq_names(buf) == []


def test_verify_fails_on_mutated_name_bytes() -> None:
    name_a, off_a, *_ = w21.parse_amp_eq_filter_name_offsets()
    buf = bytearray(_synthetic_bank0_from_rs())
    buf[off_a] = ord("X")
    errors = w21.verify_amp_eq_names(bytes(buf))
    assert any(name_a in e for e in errors)


def test_verify_fails_on_mutated_rs_offset(tmp_path: Path) -> None:
    _, off_a, *_ = w21.parse_amp_eq_filter_name_offsets()
    bad_rs = tmp_path / "amp_eq.rs"
    src = w21.AMP_EQ_RS.read_text(encoding="utf-8")
    bad_rs.write_text(src.replace(f"0x{off_a:x}", f"0x{off_a + 1:x}", 1), encoding="utf-8")
    buf = _synthetic_bank0_from_rs()
    errors = w21.verify_amp_eq_names(buf, bad_rs)
    assert len(errors) == 1


def test_main_fails_on_missing_explicit_path(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert w21.main(["--bank0-code", str(missing)]) == 1


def test_main_passes_with_synthetic_cli_path(tmp_path: Path) -> None:
    img = tmp_path / "bank0_CODE.bin"
    img.write_bytes(_synthetic_bank0_from_rs())
    assert w21.main(["--bank0-code", str(img)]) == 0


def test_parse_raises_when_citation_missing(tmp_path: Path) -> None:
    empty = tmp_path / "amp_eq.rs"
    empty.write_text("// no citation\n", encoding="utf-8")
    with pytest.raises(ValueError, match="citation not found"):
        w21.parse_amp_eq_filter_name_offsets(empty)
