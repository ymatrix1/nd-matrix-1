"""Unit tests for tools/verify_organ_piano_w20_provenance.py (including negative mutations)."""

from __future__ import annotations

import math
import pathlib
import re
import struct
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

import testskip
import verify_organ_piano_w20_provenance as mod

# Made-up word addresses for the synthetic image, not the firmware's.
MADE_UP = {
    "VOX_LP_BASE": 0x100,
    "FARFISA_TABLE_BASE": 0x400,
    "FARFISA_COUNTS_BASE": 0x300,
    "VOX_SHAPER_CENTER": 0x1200,
}


@pytest.fixture
def made_up_layout(monkeypatch: pytest.MonkeyPatch) -> None:
    for name, addr in MADE_UP.items():
        monkeypatch.setattr(mod, name, addr)
    for name in (mod.LLE_ENV, *mod.ARM_ENV, "NS4_REQUIRE_IMAGES"):
        monkeypatch.delenv(name, raising=False)


def _synthetic_sram(vox_bank_text: str, farfisa_text: str, shaper_text: str) -> bytearray:
    """Build a minimal synthetic PNO SRAM image matching the parsed Rust constants."""
    size_words = mod.VOX_SHAPER_CENTER + 513 + 16
    buf = bytearray(size_words * 4)

    def put_u32(addr: int, val: int) -> None:
        struct.pack_into("<I", buf, addr * 4, val)

    def put_f32(addr: int, val: float) -> None:
        struct.pack_into("<f", buf, addr * 4, val)

    # vox_bank CUTOFF_RATIO
    ratios = mod.parse_f32_array(vox_bank_text, "CUTOFF_RATIO", 21)
    rate_base = mod.parse_scalar_const(vox_bank_text, "RATE_BASE")
    counts = mod.parse_scalar_const(vox_bank_text, "COUNTS")
    for g in range(21):
        f0 = 0.5 * rate_base * (2.0 ** (4 * g / 12.0)) / counts
        t = math.tan(math.pi * ratios[g] * f0)
        ca = t / (1.0 + t)
        cc = 1.0 - 2.0 * ca
        base = mod.VOX_LP_BASE + 12 * g
        for j in range(4):
            put_f32(base + j, ca)
            put_f32(base + 4 + j, ca)
            put_f32(base + 8 + j, cc)

    # farfisa_wheels DECAY_C0 / LAST_ROW_EXPONENT
    decay_c0 = mod.parse_scalar_const(farfisa_text, "DECAY_C0")
    last_exp = mod.parse_int_const(farfisa_text, "LAST_ROW_EXPONENT")
    t_addr = mod.FARFISA_TABLE_BASE
    for pair in range(6):
        rows = 9 if pair == 0 else 8
        put_u32(mod.FARFISA_COUNTS_BASE + pair, rows)
        for r in range(rows):
            for lane in range(2):
                osc = 2 * pair + lane
                semi = 2.0 ** (osc / 12.0)
                if r < 7:
                    a = math.exp(-decay_c0 * (2.0**r) * semi)
                elif r == 7:
                    a = math.exp(-decay_c0 * (2.0**last_exp) * semi)
                else:
                    a = 0.0
                put_f32(t_addr + 4 + lane, a)
                put_f32(t_addr + 6 + lane, 1.0 - a)
            t_addr += 8

    # vox_shaper table
    points = mod.parse_int_const(shaper_text, "TABLE_POINTS")
    half = mod.parse_int_const(shaper_text, "TABLE_HALF")
    sinc_scale = mod.parse_scalar_const(shaper_text, "SINC_SCALE")
    shift = mod.parse_scalar_const(shaper_text, "SHIFT")
    alpha = mod.parse_scalar_const(shaper_text, "ALPHA")
    kernel = [
        mod._sinc((j - half + shift) / sinc_scale) * mod._blackman((j - half + shift) / half, alpha)
        for j in range(points)
    ]
    total = sum(kernel)
    acc = 0.0
    for idx, k in enumerate(kernel):
        acc += k
        put_f32(mod.VOX_SHAPER_CENTER - half + idx, -1.0 + 2.0 * (acc - 0.5 * k) / total)

    return buf


def _read_sources() -> tuple[str, str, str, str]:
    return (
        mod.VOX_BANK_RS.read_text(encoding="utf-8"),
        mod.FARFISA_WHEELS_RS.read_text(encoding="utf-8"),
        mod.VOX_SHAPER_RS.read_text(encoding="utf-8"),
        mod.LANE_MIX_RS.read_text(encoding="utf-8"),
    )


def test_parsers_read_live_rust_sources() -> None:
    vb, fw, vs, lm = _read_sources()
    ratios = mod.parse_f32_array(vb, "CUTOFF_RATIO", 21)
    assert len(ratios) == 21
    assert mod.parse_scalar_const(vb, "RATE_BASE") > 0
    assert mod.parse_scalar_const(fw, "DECAY_C0") > 0
    assert mod.parse_int_const(fw, "LAST_ROW_EXPONENT") == 11
    assert mod.parse_int_const(vs, "TABLE_POINTS") == 1025
    assert mod.parse_scalar_const(lm, "FIRMWARE_FRAME_RATE_HZ") > 43_000.0


def test_synthetic_image_passes_and_mutations_fail(made_up_layout: None) -> None:
    vb, fw, vs, lm = _read_sources()
    sram = _synthetic_sram(vb, fw, vs)

    ok_vox, _ = mod.verify_vox_cutoff_ratios(sram, vb)
    ok_farf, _ = mod.verify_farfisa_decay(sram, fw)
    ok_shaper, _ = mod.verify_vox_shaper_fit(sram, vs)
    assert ok_vox and ok_farf and ok_shaper

    # Mutation 1: corrupt one vox cutoff entry
    bad_vox = bytearray(sram)
    struct.pack_into("<f", bad_vox, (mod.VOX_LP_BASE + 4) * 4, 0.5)
    assert not mod.verify_vox_cutoff_ratios(bad_vox, vb)[0]

    # Mutation 2: corrupt row 0 Farfisa decay coefficient
    bad_farf = bytearray(sram)
    struct.pack_into("<f", bad_farf, (mod.FARFISA_TABLE_BASE + 4) * 4, 0.5)
    assert not mod.verify_farfisa_decay(bad_farf, fw)[0]

    # Mutation 3: corrupt one vox shaper LUT word
    bad_shaper = bytearray(sram)
    struct.pack_into("<f", bad_shaper, mod.VOX_SHAPER_CENTER * 4, 0.9)
    assert not mod.verify_vox_shaper_fit(bad_shaper, vs)[0]

    # Divergence reporter always runs cleanly and mentions delta
    msg = mod.report_frame_rate_divergence(None, fw, lm)
    assert "INFO divergence:" in msg


def test_explicit_missing_cli_paths_exit_nonzero(
    tmp_path: pathlib.Path, made_up_layout: None
) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert mod.main(["--pno-sram", str(missing)]) == 1
    # Existing synthetic sram + missing explicit arm-code still fails
    vb, fw, vs, _ = _read_sources()
    sram_path = tmp_path / "sram.bin"
    sram_path.write_bytes(_synthetic_sram(vb, fw, vs))
    assert mod.main(["--pno-sram", str(sram_path), "--arm-code", str(missing)]) == 1
    assert mod.main(["--pno-sram", str(sram_path)]) == 0


def test_missing_default_image_fails_only_when_images_are_required(
    tmp_path: pathlib.Path, made_up_layout: None, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(mod, "DEFAULT_LLE_DIR", tmp_path)
    assert mod.main([]) == 0
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert mod.main([]) == 1
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "0")
    monkeypatch.setenv(mod.LLE_ENV, str(tmp_path))
    assert mod.main([]) == 1


def _real_sram() -> bytes:
    path, _ = mod.resolve_pno_sram(None)
    if not path.is_file():
        testskip.skip("OS v1.66 PNO core1_sram.bin not found (NS4_LLE_DIR)")
    return path.read_bytes()


def _bump(literal: str, step: int) -> str:
    """`literal` with `step` added to its last written digit."""
    digits = literal.replace("_", "")
    places = len(digits.partition(".")[2])
    return f"{float(digits) + step * 10.0**-places:.{places}f}"


def test_real_image_passes() -> None:
    sram = _real_sram()
    vb, fw, vs, _ = _read_sources()
    for check, text in (
        (mod.verify_vox_cutoff_ratios, vb),
        (mod.verify_farfisa_decay, fw),
        (mod.verify_vox_shaper_fit, vs),
    ):
        ok, msg = check(sram, text)
        assert ok, msg


@pytest.mark.parametrize("step", [-1, 1])
def test_real_image_rejects_a_last_digit_change_of_every_verified_value(step: int) -> None:
    sram = _real_sram()
    vb, fw, _, _ = _read_sources()

    body = re.search(r"const CUTOFF_RATIO: \[f32; 21\] = \[([^\]]+)\]", vb)
    assert body
    entries = list(re.finditer(r"[0-9]+\.[0-9]+", body.group(1)))
    assert len(entries) == 21
    for m in entries:
        start, end = body.start(1) + m.start(), body.start(1) + m.end()
        mutated = vb[:start] + _bump(m.group(0), step) + vb[end:]
        assert not mod.verify_vox_cutoff_ratios(sram, mutated)[0], m.group(0)

    for name in ("DECAY_C0: f64", "LAST_ROW_EXPONENT: i32"):
        m = re.search(rf"const {name} = ([0-9._]+);", fw)
        assert m
        mutated = fw[: m.start(1)] + _bump(m.group(1), step) + fw[m.end(1) :]
        assert not mod.verify_farfisa_decay(sram, mutated)[0], name
