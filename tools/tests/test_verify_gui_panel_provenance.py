"""Tests for tools/verify_gui_panel_provenance.py."""

from __future__ import annotations

import os
import shutil
import struct
import zipfile
from pathlib import Path

import pytest
import verify_gui_panel_provenance as mod


def _copy_sources(dst: Path) -> None:
    for rel in (
        mod.STORE_RS,
        mod.HOST_REQ_RS,
        mod.SPLIT_RS,
        mod.NAME_RS,
        mod.PEDAL_MENU_RS,
        mod.SOUND_MENU_RS,
        mod.FW_BEHAV_RS,
        mod.GESTURE_RS,
        mod.ZONE_TABLE_RS,
    ):
        target = dst / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(mod.ROOT / rel, target)


def test_real_repo_arm_csv_passes_and_skips_without_env(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.delenv("NS4_FW_BIN", raising=False)
    monkeypatch.delenv("NS4_FACTORY_BACKUP", raising=False)
    rc = mod.main([])
    out = capsys.readouterr().out
    assert rc == 0, out
    assert "[SKIP] firmware.bank0_CODE" in out
    assert "[SKIP] backup.factory_ns4b" in out
    assert "0 FAIL" in out


def test_missing_explicit_flags_exit_2(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert mod.main(["--csv", str(missing)]) == 2
    assert mod.main(["--fw", str(missing)]) == 2
    assert mod.main(["--backup", str(missing)]) == 2


def test_mutation_store_banks_fails(tmp_path: Path) -> None:
    _copy_sources(tmp_path)
    p = tmp_path / mod.STORE_RS
    p.write_text(
        p.read_text(encoding="utf-8").replace(
            "pub const BANKS: u8 = 8;", "pub const BANKS: u8 = 7;", 1
        ),
        encoding="utf-8",
    )
    report = mod.run_verification(tmp_path, mod.ROOT / mod.DEFAULT_CSV, None, None)
    by_name = {r.name: r for r in report.results}
    assert by_name["store.BANKS_TOTAL"].status == "FAIL"


def test_mutation_split_enabled_fails(tmp_path: Path) -> None:
    _copy_sources(tmp_path)
    p = tmp_path / mod.SPLIT_RS
    p.write_text(
        p.read_text(encoding="utf-8").replace(
            "enabled: [false, true, false],",
            "enabled: [true, true, false],",
            1,
        ),
        encoding="utf-8",
    )
    report = mod.run_verification(tmp_path, mod.ROOT / mod.DEFAULT_CSV, None, None)
    by_name = {r.name: r for r in report.results}
    assert by_name["split.default_flags"].status == "FAIL"


def test_mutation_pedal_gain_range_fails(tmp_path: Path) -> None:
    _copy_sources(tmp_path)
    p = tmp_path / mod.PEDAL_MENU_RS
    p.write_text(
        p.read_text(encoding="utf-8").replace(
            "const GAIN: (f32, f32, f32) = (1.0, 10.0, 0.1);",
            "const GAIN: (f32, f32, f32) = (1.0, 12.0, 0.1);",
            1,
        ),
        encoding="utf-8",
    )
    report = mod.run_verification(tmp_path, mod.ROOT / mod.DEFAULT_CSV, None, None)
    by_name = {r.name: r for r in report.results}
    assert by_name["pedal.gain_range_default"].status == "FAIL"


def test_synthetic_firmware_passes_and_mutation_fails(tmp_path: Path) -> None:
    fw = bytearray(0x00090000)
    words = {
        0xC008325C: 0xE1A02122,
        0xC0083268: 0xE1A03123,
        0xC0083314: 0xE0833083,
        0xC0083318: 0xE1A03183,
        0xC0083408: 0xAAAAAAAB,
        0xC0083410: 0xE3A02F4B,
        0xC0083414: 0xE3A01050,
        0xC008341C: 0xE5802000,
    }
    for addr, val in words.items():
        struct.pack_into("<I", fw, addr - mod.ARM_BASE, val)
    fw_path = tmp_path / "bank0_CODE.bin"
    fw_path.write_bytes(fw)

    report = mod.run_verification(mod.ROOT, mod.ROOT / mod.DEFAULT_CSV, fw_path, None)
    assert report.failed() == 0

    _copy_sources(tmp_path)
    p = tmp_path / mod.FW_BEHAV_RS
    p.write_text(
        p.read_text(encoding="utf-8").replace(
            "pub const POLL_STEP_MS: u32 = 6;",
            "pub const POLL_STEP_MS: u32 = 5;",
            1,
        ),
        encoding="utf-8",
    )
    report_mut = mod.run_verification(tmp_path, mod.ROOT / mod.DEFAULT_CSV, fw_path, None)
    by_name = {r.name: r for r in report_mut.results}
    assert by_name["firmware.poll_step_divisor"].status == "FAIL"


def test_synthetic_backup_reports_name_divergence(tmp_path: Path) -> None:
    bk = tmp_path / "factory.ns4b"
    with zipfile.ZipFile(bk, "w") as z:
        z.writestr("Program/Bank A/The Long Dark Whl.ns4p", b"CBIN")
        z.writestr("Synth Preset/Bank 1/Cinematic Sine Pad.ns4y", b"CBIN")
    report = mod.run_verification(mod.ROOT, mod.ROOT / mod.DEFAULT_CSV, None, bk)
    by_name = {r.name: r for r in report.results}
    assert by_name["backup.program_banks"].status == "PASS"
    assert by_name["backup.max_name_len"].status == "DIVERGENCE"


@pytest.mark.skipif(
    not os.environ.get("NS4_FW_BIN") or not Path(os.environ["NS4_FW_BIN"]).is_file(),
    reason="NS4_FW_BIN not set",
)
def test_local_firmware_if_present() -> None:
    fw = Path(os.environ["NS4_FW_BIN"])
    report = mod.run_verification(mod.ROOT, mod.ROOT / mod.DEFAULT_CSV, fw, None)
    assert report.failed() == 0
