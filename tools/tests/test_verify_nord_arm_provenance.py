"""Unit tests for tools/verify_nord_arm_provenance.py (including negative mutation tests)."""

from __future__ import annotations

import copy
import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import verify_nord_arm_provenance as mod


def _arm_cmp_imm(imm: int, rd: int = 0) -> int:
    assert 0 <= imm <= 0xFF
    return 0xE350_0000 | (rd << 16) | imm


def _arm_mov_imm(imm: int, rd: int = 0) -> int:
    assert 0 <= imm <= 0xFF
    return 0xE3A0_0000 | (rd << 12) | imm


def _arm_ldr_imm(rd: int, rn: int, imm: int) -> int:
    return 0xE590_0000 | (rn << 16) | (rd << 12) | imm


def _synthetic_consts() -> dict[str, object]:
    return {
        "v166": {
            "version": 166,
            "image_len": 0x0003_0000,
            "image_hash": 0,  # filled in by _build_code_bin
            "init_array": [0xC000_02A4, 0xC000_1000, 0xC000_1004, 0xC000_1008],
            "addrs": {
                "port_object_ptr": 0xC055_B150,
                "comm_table": 0xC053_F8A4,
                "irq_table": 0xC055_F674,
            },
        },
        "v168": {
            "version": 168,
            "image_len": 0x0003_0000,
            "image_hash": 0,
            "init_array": [0xC000_02A4, 0xC000_1000, 0xC000_1004, 0xC000_1008],
            "addrs": {
                "port_object_ptr": 0xC055_B4F0,
                "comm_table": 0xC053_FC44,
                "irq_table": 0xC055_FA14,
            },
        },
        "init_entry": 0xC000_02A4,
        "bank1": 0x0400_0000,
        "bank2": 0x0800_0000,
        "autoselect": [(0, 0x01), (1, 0x7E), (0xE, 0x22), (0xF, 0x01)],
        "autoselect_accepted": {
            0x89,
            0x01,
            0xC2,
            0x7E,
            0x4F,
            0xD7,
            0x12,
            0x13,
            0x21,
            0x22,
            0x23,
            0x28,
            0x48,
        },
        "sy_chip": 3,
        "uart2_base": 0x01D0_D000,
        "uart2_irq": 61,
        "uart2_lsr": 0x14,
        "uart2_rbr": 0x00,
        "piano_type_word": 0x6E70_6E6F,
    }


def _build_code_bin(consts: dict[str, object]) -> bytes:
    buf = bytearray(0x0003_0000)
    # init_array at 0x100
    init_array = consts["v166"]["init_array"]  # type: ignore[index]
    struct.pack_into(f"<{len(init_array)}I", buf, 0x100, *init_array)
    # cell pointers at 0x200..0x208
    addrs = consts["v166"]["addrs"]  # type: ignore[index]
    struct.pack_into(
        "<3I", buf, 0x200, addrs["port_object_ptr"], addrs["comm_table"], addrs["irq_table"]
    )
    # UART2 mov #irq + literal pool entry
    struct.pack_into("<I", buf, 0x300, _arm_mov_imm(int(consts["uart2_irq"])))  # type: ignore[arg-type]
    struct.pack_into("<I", buf, 0x340, int(consts["uart2_base"]))  # type: ignore[arg-type]
    # PIANO_TYPE_WORD
    struct.pack_into("<I", buf, 0x400, int(consts["piano_type_word"]))  # type: ignore[arg-type]
    # AUTOSELECT CMP immediates in probe range
    probe_off = mod.AUTOSELECT_PROBE_RANGE[0] - mod.LOAD_BASE
    for i, val in enumerate(sorted(consts["autoselect_accepted"])):  # type: ignore[arg-type]
        struct.pack_into("<I", buf, probe_off + 4 * i, _arm_cmp_imm(val))
    data = bytes(buf)
    consts["v166"]["image_hash"] = mod.fnv1a64(data)  # type: ignore[index]
    return data


def _build_sram_bin() -> bytes:
    buf = bytearray(0x800)
    base = mod.UART2_ISR_OFFSET
    # Matches the firmware pattern: r5 = [r3, #0]; r3 = [r5, #0x14]; r9 = [r5, #0]
    struct.pack_into("<I", buf, base + 0x10, _arm_ldr_imm(5, 3, 0x00))
    struct.pack_into("<I", buf, base + 0x14, _arm_ldr_imm(3, 5, 0x14))
    struct.pack_into("<I", buf, base + 0x18, _arm_ldr_imm(9, 5, 0x00))
    struct.pack_into("<I", buf, base + 0x1C, 0xE8BD_87F0)
    return bytes(buf)


def _as_map(results: list[tuple[str, bool, str]]) -> dict[str, bool]:
    return {name: ok for name, ok, _ in results}


def test_parse_repo_constants_extracts_live_values() -> None:
    c = mod.parse_repo_constants(mod.ROOT)
    assert c["v166"]["version"] == 166  # type: ignore[index]
    assert c["v168"]["version"] == 168  # type: ignore[index]
    assert len(c["v166"]["addrs"]) == 30  # type: ignore[index]
    assert len(c["v168"]["addrs"]) == 30  # type: ignore[index]
    assert c["init_entry"] == c["v166"]["init_array"][0]  # type: ignore[index]
    assert len(c["autoselect_accepted"]) == 13  # type: ignore[arg-type]
    assert c["sy_chip"] == 3
    assert c["uart2_irq"] == 61


def test_repo_addr_csv_matches_all_known_entries(tmp_path: Path) -> None:
    c = mod.parse_repo_constants(mod.ROOT)
    res = _as_map(mod.check_addr_csv(c, mod.DEFAULT_ADDR_CSV))
    assert res["layout_v166_v168_csv"] is True

    # Negative mutation: shift one V168 address by 4 bytes
    bad = copy.deepcopy(c)
    bad["v168"]["addrs"]["main_loop"] += 4  # type: ignore[index]
    bad_res = _as_map(mod.check_addr_csv(bad, mod.DEFAULT_ADDR_CSV))
    assert bad_res["layout_v166_v168_csv"] is False


def test_code_bin_checks_pass_and_catch_mutations() -> None:
    c = _synthetic_consts()
    code = _build_code_bin(c)
    res = _as_map(mod.check_code_bin(c, code))
    assert all(res.values()), f"expected all True, got {res}"

    # Duplicate INIT_ENTRY must fail uniqueness
    dup = bytearray(code)
    struct.pack_into("<I", dup, 0x500, int(c["init_entry"]))  # type: ignore[arg-type]
    c_dup = copy.deepcopy(c)
    c_dup["v166"]["image_hash"] = mod.fnv1a64(bytes(dup))  # type: ignore[index]
    assert _as_map(mod.check_code_bin(c_dup, bytes(dup)))["discover_init_entry_unique"] is False

    # Mutated image_hash must fail
    c_hash = copy.deepcopy(c)
    c_hash["v166"]["image_hash"] ^= 1  # type: ignore[index]
    assert _as_map(mod.check_code_bin(c_hash, code))["v166_image_hash"] is False

    # Mutated AUTOSELECT accepted ID must fail
    c_auto = copy.deepcopy(c)
    c_auto["autoselect_accepted"].add(0x99)  # type: ignore[attr-defined]
    assert _as_map(mod.check_code_bin(c_auto, code))["flash_autoselect_probe_ids"] is False

    # Mutated UART2 IRQ must fail
    c_irq = copy.deepcopy(c)
    c_irq["uart2_irq"] = 62
    assert _as_map(mod.check_code_bin(c_irq, code))["uart2_base_and_irq"] is False

    # Mutated PIANO_TYPE_WORD must fail
    c_lib = copy.deepcopy(c)
    c_lib["piano_type_word"] = 0xDEAD_BEEF
    assert _as_map(mod.check_code_bin(c_lib, code))["library_piano_type_word"] is False


def test_sram_bin_check_pass_and_mutation() -> None:
    c = _synthetic_consts()
    sram = _build_sram_bin()
    assert _as_map(mod.check_sram_bin(c, sram))["uart2_isr_lsr_rbr"] is True

    c_bad = copy.deepcopy(c)
    c_bad["uart2_lsr"] = 0x18
    assert _as_map(mod.check_sram_bin(c_bad, sram))["uart2_isr_lsr_rbr"] is False


def test_boot_log_check_pass_and_mutations(tmp_path: Path) -> None:
    c = _synthetic_consts()
    log = tmp_path / "boot_log.jsonl"
    rows = [
        {"chip": "SY", "comm": 3, "w1": "0x04000000", "w2": "0x000000f0"},
        {"chip": "SY", "comm": 3, "w1": "0x08000000", "w2": "0x00008000"},
        {"chip": "SMP", "comm": 4, "w1": "0x04000285", "w2": "0x00000098"},
    ]
    log.write_text("\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8")
    res = _as_map(mod.check_boot_log(c, log))
    assert res["dsp_return_sy_chip"] is True
    assert res["flash_dev_bank_writes"] is True

    # Negative: wrong SY comm
    bad_rows = [{"chip": "SY", "comm": 2, "w1": "0x04000000", "w2": "0x000000f0"}]
    bad_log = tmp_path / "bad.jsonl"
    bad_log.write_text("\n".join(json.dumps(r) for r in bad_rows) + "\n", encoding="utf-8")
    assert _as_map(mod.check_boot_log(c, bad_log))["dsp_return_sy_chip"] is False

    # Negative: unexpected 0xA0 program command
    cmd_rows = [
        {"chip": "SY", "comm": 3, "w1": "0x04000000", "w2": "0x000000a0"},
        {"chip": "SY", "comm": 3, "w1": "0x08000000", "w2": "0x00008000"},
    ]
    cmd_log = tmp_path / "cmd.jsonl"
    cmd_log.write_text("\n".join(json.dumps(r) for r in cmd_rows) + "\n", encoding="utf-8")
    assert _as_map(mod.check_boot_log(c, cmd_log))["flash_dev_bank_writes"] is False


def test_explicit_missing_flag_returns_nonzero(tmp_path: Path) -> None:
    missing = str(tmp_path / "does_not_exist.bin")
    assert mod.main(["--code", missing]) != 0
    assert mod.main(["--sram", missing]) != 0
    assert mod.main(["--boot-log", missing]) != 0
    assert mod.main(["--addr-csv", missing]) != 0
