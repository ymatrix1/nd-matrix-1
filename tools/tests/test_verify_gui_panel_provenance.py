"""Tests for tools/verify_gui_panel_provenance.py.

The firmware and backup fixtures are made up: invented addresses, values, key ids and names.
"""

from __future__ import annotations

import os
import shutil
import struct
import zipfile
from pathlib import Path

import arm_key_timing as kt
import arm_xref as ax
import pytest
import testskip
import verify_gui_panel_provenance as mod

CSV = mod.ROOT / mod.DEFAULT_CSV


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


def _mutate(root: Path, rel: str, old: str, new: str) -> None:
    p = root / rel
    src = p.read_text(encoding="utf-8")
    assert old in src, (rel, old)
    p.write_text(src.replace(old, new, 1), encoding="utf-8")


def _status(report: mod.Report) -> dict[str, str]:
    return {r.name: r.status for r in report.results}


@pytest.mark.parametrize(
    ("rel", "old", "new", "check"),
    [
        (mod.STORE_RS, "const BANKS: u8 = 8;", "const BANKS: u8 = 7;", "store.BANKS_TOTAL"),
        (mod.STORE_RS, "(`0x32`)", "(`0x33`)", "csv.parameter_ids"),
        (mod.HOST_REQ_RS, "Total of 512", "Total of 511", "host_requests.location_total"),
        (mod.HOST_REQ_RS, "u16 = 128;", "u16 = 64;", "host_requests.pc_layout"),
        (mod.SPLIT_RS, "[false, true, false]", "[true, true, false]", "split.default_flags"),
        (mod.SPLIT_RS, "`SPLIT_NOTES[1]` = 41", "`SPLIT_NOTES[1]` = 42", "split.cited_notes"),
        (mod.PEDAL_MENU_RS, "(1.0, 10.0, 0.1)", "(1.0, 12.0, 0.1)", "pedal.gain_range_default"),
        (mod.PEDAL_MENU_RS, "GAIN, 1.0,", "GAIN, 5.0,", "pedal.gain_row_default"),
        (
            mod.SOUND_MENU_RS,
            "(-6.0, 6.0, 0.5)",
            "(-6.0, 9.0, 0.5)",
            "sound.noise_res_range_default",
        ),
    ],
)
def test_mutation_of_a_committed_value_fails(
    tmp_path: Path, rel: str, old: str, new: str, check: str
) -> None:
    _copy_sources(tmp_path)
    assert _status(mod.run_verification(tmp_path, CSV, None, None))[check] == "PASS"
    _mutate(tmp_path, rel, old, new)
    assert _status(mod.run_verification(tmp_path, CSV, None, None))[check] == "FAIL"


def test_missing_explicit_flags_exit_2(tmp_path: Path) -> None:
    missing = tmp_path / "does_not_exist.bin"
    assert mod.main(["--csv", str(missing)]) == 2
    assert mod.main(["--fw", str(missing)]) == 2
    assert mod.main(["--backup", str(missing)]) == 2


def test_absent_data_skips_and_fails_only_when_images_are_required(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], tmp_path: Path
) -> None:
    monkeypatch.setenv("NS4_FW_BIN", str(tmp_path / "none.bin"))
    monkeypatch.setenv("NS4_FACTORY_BACKUP", str(tmp_path / "none.ns4b"))
    monkeypatch.delenv("NS4_REQUIRE_IMAGES", raising=False)
    assert mod.main([]) == 0
    out = capsys.readouterr().out
    assert "[SKIP] firmware.bank0_CODE" in out
    assert "[SKIP] backup.factory_ns4b" in out
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert mod.main([]) == 1


# --- made-up firmware image ---------------------------------------------------------------

SETTER, DEFAULTS, INIT, SCALE = 0x400, 0x500, 0x600, 0x800
MAGIC_FIFTH = 0xCCCCCCCD  # (x * this) >> 34 == x // 5


def _mov(rd: int, value: int) -> int:
    for rot in range(16):
        imm = ((value << (rot * 2)) | (value >> (32 - rot * 2))) & 0xFFFFFFFF if rot else value
        if imm <= 0xFF:
            return 0xE3A00000 | (rd << 12) | (rot << 8) | imm
    raise ValueError(value)


def _lsr(reg: int, n: int) -> int:
    return 0xE1A00020 | (reg << 12) | (n << 7) | reg


def _str_r0(rd: int, offset: int) -> int:
    return 0xE5800000 | (rd << 12) | offset  # STR rd, [r0, #offset]


def _add_lsl(reg: int, n: int) -> int:
    return 0xE0800000 | (reg << 16) | (reg << 12) | (n << 7) | reg


def _lsl(reg: int, n: int) -> int:
    return 0xE1A00000 | (reg << 12) | (n << 7) | reg


def _fake_image(monkeypatch: pytest.MonkeyPatch) -> bytes:
    base = ax.LOAD_BASE
    for name, off in (("SETTER", SETTER), ("DEFAULTS_ROUTINE", DEFAULTS), ("INIT_START", INIT)):
        monkeypatch.setattr(kt, name, base + off)
    monkeypatch.setattr(kt, "INIT_END", base + INIT + 0x100)
    monkeypatch.setattr(mod, "SCALE_ADD", base + SCALE)
    image = bytearray(0x900)

    def put(off: int, words: list[int]) -> None:
        struct.pack_into(f"<{len(words)}I", image, off, *words)

    # setter: load the multiplier (literal at +0x40), two right shifts by 2
    put(SETTER, [0xE59F7000 | (0x40 - 8), _lsr(6, 2), _lsr(5, 2)])
    put(SETTER + 0x40, [MAGIC_FIFTH])
    # defaults: hold 704, repeat 96, press word 248, stored at offsets 0, 4, 8
    put(DEFAULTS, [_mov(4, 704), _mov(5, 96), _mov(6, 248)])
    bx_lr = 0xE12FFF1E
    put(DEFAULTS + 12, [_str_r0(4, 0), _str_r0(5, 4), _str_r0(6, 8), bx_lr])
    # key table: (key, hold, repeat)
    at = INIT
    for key, hold, repeat in ((7, 904, 0), (8, 904, 0), (9, 904, 0), (20, 608, 0), (21, 608, 40)):
        call = 0xEB000000 | (((SETTER - (at + 12 + 8)) >> 2) & 0xFFFFFF)
        put(at, [_mov(1, key), _mov(2, hold), _mov(3, repeat), call])
        at += 16
    # scale: r9 * (1 + 4) * 2
    put(SCALE, [_add_lsl(9, 2), _lsl(9, 1)])
    return bytes(image)


def _fake_sources(root: Path) -> None:
    _copy_sources(root)
    for name, value in (("POLL_STEP_MS", (6, 5)), ("DEFAULT_HOLD_MS", (300, 704))):
        _mutate(root, mod.FW_BEHAV_RS, f"{name}: u32 = {value[0]};", f"{name}: u32 = {value[1]};")
    _mutate(root, mod.FW_BEHAV_RS, "MS: u32 = 80;", "MS: u32 = 96;")
    _mutate(root, mod.FW_BEHAV_RS, "[48, 49, 81]", "[7, 8, 9]")
    _mutate(root, mod.GESTURE_RS, "const HOLD_MS: u32 = 500;", "const HOLD_MS: u32 = 608;")
    _mutate(root, mod.GESTURE_RS, "HOLD_MS_MORPH: u32 = 1000;", "HOLD_MS_MORPH: u32 = 904;")
    _mutate(root, mod.GESTURE_RS, "TAP_MS: u32 = 300;", "TAP_MS: u32 = 248;")
    _mutate(root, mod.GESTURE_RS, "of 35 of the 49 keys", "of 2 of the 5 keys")
    _mutate(root, mod.GESTURE_RS, "scales it by 24", "scales it by 10")


@pytest.mark.parametrize(
    ("rel", "old", "new", "check"),
    [
        (mod.FW_BEHAV_RS, "POLL_STEP_MS: u32 = 5;", "POLL_STEP_MS: u32 = 4;", "poll_step_divisor"),
        (mod.FW_BEHAV_RS, "MS: u32 = 96;", "MS: u32 = 97;", "key_object_defaults"),
        (mod.GESTURE_RS, "TAP_MS: u32 = 248;", "TAP_MS: u32 = 249;", "key_object_defaults"),
        (mod.GESTURE_RS, "HOLD_MS: u32 = 608;", "HOLD_MS: u32 = 904;", "hold_ms"),
        (mod.GESTURE_RS, "MORPH: u32 = 904;", "MORPH: u32 = 608;", "hold_ms_morph"),
        (mod.GESTURE_RS, "by 10", "by 12", "double_press_scale"),
    ],
)
def test_made_up_firmware_passes_and_mutation_fails(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, rel: str, old: str, new: str, check: str
) -> None:
    fw = tmp_path / "fw.bin"
    fw.write_bytes(_fake_image(monkeypatch))
    _fake_sources(tmp_path)
    report = mod.run_verification(tmp_path, CSV, fw, None)
    (name,) = [n for n in _status(report) if n.endswith("." + check)]
    assert report.failed() == 0, report.results
    _mutate(tmp_path, rel, old, new)
    assert _status(mod.run_verification(tmp_path, CSV, fw, None))[name] == "FAIL"


def test_made_up_backup_checks_banks_and_name_lengths(tmp_path: Path) -> None:
    bk = tmp_path / "factory.ns4b"
    with zipfile.ZipFile(bk, "w") as z:
        for bank in "ABCDEF":
            for i in range(64):
                stem = "x" * 17 if bank == "A" and i == 0 else f"p{i}"
                z.writestr(f"Program/Bank {bank}/{stem}.ns4p", b"")
        for ext, length in (("ns4n", 17), ("ns4y", 18), ("ns4o", 16)):
            z.writestr(f"Other/Bank 1/{'y' * length}.{ext}", b"")
    _copy_sources(tmp_path)
    status = _status(mod.run_verification(tmp_path, CSV, None, bk))
    assert status["backup.program_banks"] == "PASS"
    assert status["backup.max_name_len"] == "DIVERGENCE"
    _mutate(tmp_path, mod.STORE_RS, "populates 6 banks", "populates 5 banks")
    _mutate(tmp_path, mod.NAME_RS, "`.ns4y` = 18", "`.ns4y` = 19")
    status = _status(mod.run_verification(tmp_path, CSV, None, bk))
    assert status["backup.program_banks"] == "FAIL"
    assert status["backup.max_name_len"] == "FAIL"


def test_local_firmware_and_backup(monkeypatch: pytest.MonkeyPatch) -> None:
    fw = Path(os.environ.get("NS4_FW_BIN") or mod.ROOT / mod.DEFAULT_FW)
    backup = Path(os.environ.get("NS4_FACTORY_BACKUP") or mod.ROOT / mod.DEFAULT_BACKUP)
    if not fw.is_file():
        testskip.skip("no v1.66 bank0_CODE.bin")
    if not backup.is_file():
        testskip.skip("no factory backup")
    report = mod.run_verification(mod.ROOT, CSV, fw, backup)
    assert report.failed() == 0, report.results
    assert report.skipped() == 0
