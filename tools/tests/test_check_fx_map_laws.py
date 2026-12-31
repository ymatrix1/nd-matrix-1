"""Unit tests for tools/check_fx_map_laws.py."""

from __future__ import annotations

import json
import struct
from pathlib import Path

import check_fx_map_laws as mod


def test_committed_csv_checks_pass() -> None:
    src = mod.parse_fw_map_rs()
    assert mod.check_param_fits(src) == []
    assert mod.check_reverb_amt(src) == []
    assert mod.check_small_id_laws(src) == []


def test_main_returns_zero_without_local_images() -> None:
    assert mod.main([]) == 0


def test_reverb_and_delay_endpoints() -> None:
    src = mod.parse_fw_map_rs()
    assert src.delay_send(0.0) == 0.0
    assert src.delay_send(64.0) == 1.0
    assert src.delay_dry(0.0) == 1.0
    assert src.delay_dry(64.0) == 1.0
    assert src.reverb_send(0.0) == 0.0
    assert src.reverb_send(127.0) == 1.0
    assert src.reverb_dry(127.0) == 0.0


def test_mutated_fw_map_rs_fails(tmp_path: Path) -> None:
    orig = mod.FW_MAP_RS.read_text(encoding="utf-8")
    mutations = [
        ("1.0 + 5.72 * u * u", "1.0 + 9.99 * u * u"),
        ("v / 254.0", "v / 200.0"),
        ("0x3DD1_0AC8", "0x3DD1_0000"),
        ("0xBF5279D0", "0xBF520000"),
    ]
    for old, new in mutations:
        assert old in orig
        mut = tmp_path / "fw_map.rs"
        mut.write_text(orig.replace(old, new, 1), encoding="utf-8")
        assert mod.main(["--fw-map", str(mut)]) == 1, f"mutation {old} -> {new} should fail"


def test_missing_optional_paths_fail(tmp_path: Path) -> None:
    missing = str(tmp_path / "does-not-exist.bin")
    assert mod.main(["--bank0", missing]) == 1
    assert mod.main(["--boot-log", missing]) == 1
    assert mod.main(["--core1", missing]) == 1


def test_optional_bank0_boot_log_and_core1_checks(tmp_path: Path) -> None:
    src = mod.parse_fw_map_rs()

    bank0 = tmp_path / "bank0.bin"
    buf = bytearray(0x12798)
    for off, word in src.bank0_cmp_offsets().items():
        struct.pack_into("<I", buf, off, word)
    bank0.write_bytes(buf)
    assert mod.check_bank0(src, bank0) == []

    boot_log = tmp_path / "boot_log.jsonl"
    lines = [
        json.dumps({"dm": dm, "w2": f"0x{word:08x}"}) for dm, word in src.boot_cmp_dm().items()
    ]
    boot_log.write_text("\n".join(lines), encoding="utf-8")
    assert mod.check_boot_log(src, boot_log) == []

    core1 = tmp_path / "core1.bin"
    c1 = bytearray(4 * 0xB0150)
    for dm_hex, word in src.boot_cmp_dm().items():
        struct.pack_into("<I", c1, 4 * int(dm_hex, 16), word)
    core1.write_bytes(c1)
    assert mod.check_core1(src, core1) == []
