"""Tests for ``tools/verify_core_fx_w18_provenance.py``."""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import testskip  # noqa: E402
import verify_core_fx_w18_provenance as w18  # noqa: E402


def test_repo_provenance_passes() -> None:
    rc = w18.main([])
    assert rc == 0


def test_missing_explicit_bank0_fails(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist_bank0_CODE.bin"
    rc = w18.main(["--bank0", str(missing)])
    assert rc != 0


def _bump_number(text: str, after: str, pattern: str, base: int) -> str:
    """Add 1 to the first number that `pattern` matches after the marker `after`."""
    m = re.compile(pattern).search(text, text.index(after) + len(after))
    assert m
    value = int(m.group(0).replace("_", ""), base) + 1
    new = f"0x{value:X}" if base == 16 else str(value)
    return text[: m.start()] + new + text[m.end() :]


def _mutated(tmp_path: Path, src: Path, after: str, pattern: str, base: int = 16) -> Path:
    out = tmp_path / src.name
    out.write_text(_bump_number(src.read_text(encoding="utf-8"), after, pattern, base), "utf-8")
    return out


HEX = r"0x[0-9A-Fa-f_]+"


@pytest.mark.parametrize("name", ["CMP_RESPONSE_ATTACK_WORDS", "CMP_RESPONSE_RELEASE_WORDS"])
def test_corrupted_cmp_response_fails(tmp_path: Path, name: str) -> None:
    bad = _mutated(tmp_path, w18.FW_MAP_RS, f"const {name}: [u32; 2] =", HEX)
    assert w18.verify_cmp_response_csv(bad, w18.FX_SMALL_ID_LAWS)


def test_corrupted_tone_shelf_gain_fails(tmp_path: Path) -> None:
    bad = _mutated(tmp_path, w18.FW_MAP_RS, "const TONE_SHELF_GAIN", HEX)
    assert w18.verify_tone_tables_csv(bad, w18.FX_PARAM_FITS)


def test_corrupted_tone_counts_fails(tmp_path: Path) -> None:
    bad = _mutated(tmp_path, w18.FW_MAP_RS, "const TONE_COUNTS: [i32; 13] =", r"-\d+", 10)
    assert w18.verify_tone_tables_csv(bad, w18.FX_PARAM_FITS)


def test_corrupted_reverb_mix_default_fails(tmp_path: Path) -> None:
    bad_mod = tmp_path / "mod.rs"
    shutil.copy2(w18.FX_MOD_RS, bad_mod)
    text = bad_mod.read_text(encoding="utf-8")
    mutated = text.replace("reverb_mix: 38.0 / 127.0", "reverb_mix: 39.0 / 127.0", 1)
    assert mutated != text
    bad_mod.write_text(mutated, encoding="utf-8")
    assert w18.verify_mod_and_dyn_constants(bad_mod, w18.MOD1_DYN_RS)


def test_mod1_dyn_option_is_used(tmp_path: Path) -> None:
    bad = tmp_path / "mod1_dynamic.rs"
    text = w18.MOD1_DYN_RS.read_text(encoding="utf-8")
    mutated = text.replace("PUMP_PED_ON: f32 = 64.0", "PUMP_PED_ON: f32 = 65.0", 1)
    assert mutated != text
    bad.write_text(mutated, encoding="utf-8")
    assert w18.main(["--mod1-dyn-rs", str(bad)]) == 1


def _synthetic_bank0(tmp_path: Path) -> tuple[Path, Path]:
    """A made-up `fw_map.rs` and image: made-up words at made-up offsets."""
    rs = tmp_path / "made_up.rs"
    rs.write_text(
        "/// `bank0_CODE.bin` at `0x10` / `0x20`\n"
        "pub const CMP_RESPONSE_ATTACK_WORDS: [u32; 2] = [0x1111_1111, 0x2222_2222];\n"
        "/// `bank0_CODE.bin` at `0x30` /\n/// `0x40`\n"
        "pub const CMP_RESPONSE_RELEASE_WORDS: [u32; 2] = [0x3333_3333, 0x4444_4444];\n",
        encoding="utf-8",
    )
    image = bytearray(0x80)
    for offset, byte in ((0x10, 0x11), (0x20, 0x22), (0x30, 0x33), (0x40, 0x44)):
        image[offset : offset + 4] = bytes([byte]) * 4
    path = tmp_path / "bank0_CODE.bin"
    path.write_bytes(image)
    return rs, path


def test_words_must_hit_once_at_the_cited_offsets(tmp_path: Path) -> None:
    rs, image = _synthetic_bank0(tmp_path)
    assert w18.verify_cmp_response_bank0(rs, image)[0] == []

    moved = tmp_path / "moved.rs"
    moved.write_text(rs.read_text("utf-8").replace("`0x20`", "`0x24`"), "utf-8")
    assert w18.verify_cmp_response_bank0(moved, image)[0]

    twice = bytearray(image.read_bytes())
    twice[0x60:0x64] = bytes([0x11]) * 4
    image.write_bytes(twice)
    assert w18.verify_cmp_response_bank0(rs, image)[0]


def _real_bank0() -> Path:
    path, _ = w18.resolve_bank0(None)
    if not path.is_file():
        testskip.skip("OS v1.66 bank0_CODE.bin not found (verify_core_fx_w18_provenance)")
    return path


def test_real_bank0_passes_and_moved_offsets_fail(tmp_path: Path) -> None:
    bank0 = _real_bank0()
    assert w18.verify_cmp_response_bank0(w18.FW_MAP_RS, bank0)[0] == []
    for name in ("CMP_RESPONSE_ATTACK_WORDS", "CMP_RESPONSE_RELEASE_WORDS"):
        cited = w18.parse_cited_offsets(w18.FW_MAP_RS, name)
        for offset in cited:
            text = w18.FW_MAP_RS.read_text(encoding="utf-8")
            old = f"`0x{offset:06X}`"
            assert text.count(old) == 1
            bad = tmp_path / "fw_map.rs"
            bad.write_text(text.replace(old, f"`0x{offset + 4:06X}`"), "utf-8")
            assert w18.verify_cmp_response_bank0(bad, bank0)[0], (name, offset)


def test_missing_bank0_fails_only_when_images_are_required(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in w18.BANK0_ENV:
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(w18, "DEFAULT_BANK0", tmp_path / "bank0_CODE.bin")
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "0")
    assert w18.main([]) == 0
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert w18.main([]) == 1
