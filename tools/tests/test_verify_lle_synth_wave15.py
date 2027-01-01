"""Unit tests for tools/verify_lle_synth_wave15.py (including negative mutation tests)."""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_lle_synth_wave15 as v


def test_committed_data_checks_pass_and_skip_cleanly_without_images():
    ok, lines = v.run_all(code_path=None, org2_path=None, pno1_path=None)
    assert ok, "\n".join(lines)
    assert any("[PASS] arp_events:" in line for line in lines)
    assert any("[PASS] hw_saw_stage_rate:" in line for line in lines)
    assert any("[PASS] fw_osc_ctrl_arm_words:" in line for line in lines)
    assert any("[SKIP] arm_image:" in line for line in lines)
    assert any("[SKIP] sharc_srams:" in line for line in lines)


def test_mutation_arp_fraction_fails():
    consts = v.load_constants()
    consts["arp_e_fraction"] = 0.75
    ok, msg = v.check_arp_events(consts)
    assert not ok
    assert "arp_events:" in msg


def test_mutation_osc_ctrl_scale_fails():
    consts = v.load_constants()
    consts["osc_spread_scale"] = 1.0
    ok, msg = v.check_osc_ctrl_arm_words(consts)
    assert not ok
    assert "fw_osc_ctrl_arm_words:" in msg


def test_missing_constant_raises(tmp_path: Path):
    shutil.copytree(v.SYNTH_DIR, tmp_path / "synth")
    target = tmp_path / "synth" / "arp_gate.rs"
    target.write_text(
        target.read_text(encoding="utf-8").replace("FIRMWARE_E_FRACTION", "RENAMED_CONST"),
        encoding="utf-8",
    )
    try:
        v.load_constants(tmp_path / "synth")
    except ValueError as exc:
        assert "FIRMWARE_E_FRACTION" in str(exc)
    else:
        raise AssertionError("Expected ValueError for missing constant")


def test_synthetic_arm_and_sharc_checks_fail_on_bad_values(tmp_path: Path):
    consts = v.load_constants()
    fake_code = tmp_path / "bank0_CODE.bin"
    fake_code.write_bytes(b"\x00" * 0x30_0000)
    arm_res = dict((label, ok) for label, ok, _ in v.check_arm_image(consts, fake_code))
    assert not arm_res["arm_arp_boot_grid"]
    assert not arm_res["arm_vibrato_delay_tables"]
    assert not arm_res["arm_control_tick_hz"]
    assert not arm_res["arm_sy_frame_rate_literal"]

    fake_org = tmp_path / "core2_sram.bin"
    fake_org.write_bytes(b"\x00" * 0x40_0000)
    fake_pno = tmp_path / "core1_sram.bin"
    fake_pno.write_bytes(b"\x00" * 0x40_0000)
    sharc_res = dict(
        (label, ok) for label, ok, _ in v.check_sharc_srams(consts, fake_org, fake_pno)
    )
    assert not sharc_res["sharc_strip_cutoff_table"]
    assert not sharc_res["sharc_lfo_smooth_coef"]
    assert not sharc_res["sharc_sine_hp_coef"]
    assert not sharc_res["sharc_lfo_sh_seeds"]
