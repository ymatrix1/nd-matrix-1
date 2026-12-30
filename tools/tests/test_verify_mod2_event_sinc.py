"""Unit and negative-mutation tests for `tools/verify_mod2_event_sinc.py`."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import verify_mod2_event_sinc as v  # noqa: E402


def test_repo_files_pass_verifier() -> None:
    assert (
        v.verify_fw_mod2(
            v.DEFAULT_FW_MOD2,
            v.DEFAULT_DENSE_CSV,
            v.DEFAULT_JOINT_CSV,
            v.DEFAULT_ROWS_CSV,
            None,
        )
        == []
    )
    assert (
        v.verify_event_mod(
            v.DEFAULT_EVENT_MOD,
            v.DEFAULT_MIDI_RS,
            v.DEFAULT_ARM_EVENTS,
            None,
        )
        == []
    )
    assert v.verify_step_join(v.DEFAULT_STEP_JOIN, v.DEFAULT_PITCH_LAW) == []


def test_mutation_fw_mod2_mix_slope_fails(tmp_path: Path) -> None:
    mutated = tmp_path / "fw_mod2.rs"
    text = v.DEFAULT_FW_MOD2.read_text(encoding="utf-8")
    assert "const MIX_SLOPE: f32 = 0.011_133_859;" in text
    mutated.write_text(
        text.replace(
            "const MIX_SLOPE: f32 = 0.011_133_859;", "const MIX_SLOPE: f32 = 0.011_500_000;"
        ),
        encoding="utf-8",
    )
    errs = v.verify_fw_mod2(
        mutated, v.DEFAULT_DENSE_CSV, v.DEFAULT_JOINT_CSV, v.DEFAULT_ROWS_CSV, None
    )
    assert any("c[-3]" in e for e in errs)


def test_mutation_fw_mod2_k_word_fails(tmp_path: Path) -> None:
    mutated = tmp_path / "fw_mod2.rs"
    text = v.DEFAULT_FW_MOD2.read_text(encoding="utf-8")
    mutated.write_text(
        text.replace("const K: u32 = 0x3F7D_A3C2;", "const K: u32 = 0x3F7D_A3C3;"),
        encoding="utf-8",
    )
    errs = v.verify_fw_mod2(
        mutated, v.DEFAULT_DENSE_CSV, v.DEFAULT_JOINT_CSV, v.DEFAULT_ROWS_CSV, None
    )
    assert any("phas0,25" in e for e in errs)


def test_mutation_event_mod_missing_cc_fails(tmp_path: Path) -> None:
    mutated = tmp_path / "mod.rs"
    text = v.DEFAULT_EVENT_MOD.read_text(encoding="utf-8")
    mutated.write_text(text.replace("cc::CONTROL_PEDAL", "cc::MOD_WHEEL"), encoding="utf-8")
    errs = v.verify_event_mod(mutated, v.DEFAULT_MIDI_RS, v.DEFAULT_ARM_EVENTS, None)
    assert any("CONTROL_PEDAL" in e for e in errs)


def test_mutation_step_join_frames_fails(tmp_path: Path) -> None:
    mutated = tmp_path / "step_join.rs"
    text = v.DEFAULT_STEP_JOIN.read_text(encoding="utf-8")
    mutated.write_text(
        text.replace(
            "pub const FRAMES_PER_SY_INTERRUPT: f64 = 2.0;",
            "pub const FRAMES_PER_SY_INTERRUPT: f64 = 4.0;",
        ),
        encoding="utf-8",
    )
    errs = v.verify_step_join(mutated, v.DEFAULT_PITCH_LAW)
    assert any("FRAMES_PER_SY_INTERRUPT" in e for e in errs)


def test_mutation_step_join_oracle_word_fails(tmp_path: Path) -> None:
    mutated = tmp_path / "step_join.rs"
    text = v.DEFAULT_STEP_JOIN.read_text(encoding="utf-8")
    mutated.write_text(
        text.replace("0x00CE_C5D9", "0x00FF_C5D9"),
        encoding="utf-8",
    )
    errs = v.verify_step_join(mutated, v.DEFAULT_PITCH_LAW)
    assert any("key 60" in e for e in errs)


def test_explicit_missing_firmware_flag_errors(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert v.main(["--bank0-code", str(missing)]) == 1
    assert v.main(["--core1-sram", str(missing)]) == 1
