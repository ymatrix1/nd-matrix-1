from __future__ import annotations

import shutil
import struct
from pathlib import Path

import pytest
import testskip
import verify_organ_rotary_vox as mod

LOCAL_CODE_BIN = Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin")


def test_parse_and_verify_research_data_passes():
    consts = mod.parse_rust_constants()
    assert consts.rotary_crossover_hz == 800.0
    assert len(consts.rotary_balances) == 5
    assert consts.model_values == {"B3": 0, "Vox": 1, "Farfisa": 2, "Pipe1": 3, "Pipe2": 4}
    assert abs(consts.tick_seconds - (1.0 / 24_000.0)) < 1e-12
    assert consts.on_delays == {0: 3, 2: 17, 5: 17, 10: 47}
    assert consts.off_delays == {0: 37, 2: 7, 5: 7, 10: 1}
    notes = mod.verify_research_data(consts)
    assert any("PASS models_csv" in n for n in notes)
    assert any("PASS timers_json" in n for n in notes)
    assert any("PASS keydelay_json" in n for n in notes)
    assert any("PASS keydown_csv" in n for n in notes)


def test_negative_mutation_fails_verification(tmp_path: Path):
    types_copy = tmp_path / "types.rs"
    vox_copy = tmp_path / "vox_timeline.rs"
    cab_copy = tmp_path / "rotary_cabinet.rs"
    shutil.copy2(mod.DEFAULT_TYPES_RS, types_copy)
    shutil.copy2(mod.DEFAULT_VOX_RS, vox_copy)
    shutil.copy2(mod.DEFAULT_CAB_RS, cab_copy)

    # Mutate OrganModel::firmware_value (Vox: 1 -> 2)
    types_copy.write_text(
        types_copy.read_text(encoding="utf-8").replace("Self::Vox => 1,", "Self::Vox => 2,"),
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match="model Vox"):
        mod.verify_research_data(mod.parse_rust_constants(types_copy, vox_copy, cab_copy))

    # Restore types.rs and mutate TICK_SECONDS (24_000.0 -> 1_000.0)
    shutil.copy2(mod.DEFAULT_TYPES_RS, types_copy)
    vox_copy.write_text(
        vox_copy.read_text(encoding="utf-8").replace("1.0 / 24_000.0", "1.0 / 1_000.0"),
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match="TICK_SECONDS"):
        mod.verify_research_data(mod.parse_rust_constants(types_copy, vox_copy, cab_copy))

    # Restore vox_timeline.rs and mutate on_delay (17 -> 18)
    shutil.copy2(mod.DEFAULT_VOX_RS, vox_copy)
    vox_copy.write_text(
        vox_copy.read_text(encoding="utf-8").replace("2..=5 => 17,", "2..=5 => 18,"),
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match="keydelay"):
        mod.verify_research_data(mod.parse_rust_constants(types_copy, vox_copy, cab_copy))

    # Restore vox_timeline.rs and mutate off_delay (37 -> 38)
    shutil.copy2(mod.DEFAULT_VOX_RS, vox_copy)
    vox_copy.write_text(
        vox_copy.read_text(encoding="utf-8").replace("0..=1 => 37,", "0..=1 => 38,"),
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match="keydown_csv off"):
        mod.verify_research_data(mod.parse_rust_constants(types_copy, vox_copy, cab_copy))


def test_explicit_missing_code_flag_fails(tmp_path: Path):
    missing = tmp_path / "does_not_exist_bank0_CODE.bin"
    assert mod.main(["--code", str(missing)]) == 1


def test_synthetic_800_literal_classifier():
    # Minimal ARM snippet: ldr r0, [pc, #0x10]; nop; nop; cmp r0, #0x12c; nop; nop; 800.0f32
    buf = bytearray(0x40)
    struct.pack_into("<I", buf, 0x00, 0xE59F0010)  # ldr r0, [pc, #0x10] -> 0x18
    struct.pack_into("<I", buf, 0x0C, mod.CMP_R0_300)
    struct.pack_into("<f", buf, 0x18, 800.0)
    assert mod.check_literal_800_is_table_multiplier(bytes(buf), mod.ARM_BASE + 0x18) == (True, 1)

    # Mutate cmp r0, #0x12c -> nop: classifier must report False
    struct.pack_into("<I", buf, 0x0C, 0xE1A00000)
    assert mod.check_literal_800_is_table_multiplier(bytes(buf), mod.ARM_BASE + 0x18) == (False, 1)


def test_arm_image_when_present():
    code_path = mod.DEFAULT_CODE_BIN if mod.DEFAULT_CODE_BIN.is_file() else LOCAL_CODE_BIN
    if not code_path.is_file():
        testskip.skip("local v1.66 bank0_CODE.bin not available")
    consts = mod.parse_rust_constants()
    notes = mod.verify_arm_image(consts, code_path)
    assert any("PASS arm_balances" in n for n in notes)
    assert any("PASS arm_models" in n for n in notes)
    assert any("PASS arm_timer" in n for n in notes)
    assert any("INFO arm_crossover_800" in n for n in notes)
