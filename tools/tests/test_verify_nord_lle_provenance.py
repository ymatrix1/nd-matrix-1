"""Tests for tools/verify_nord_lle_provenance.py. Every value and layout here is made up."""

from __future__ import annotations

import json
import struct
from pathlib import Path

import pytest
import testskip
import verify_nord_lle_provenance as v

BASE = v.ARM_CODE_BASE
TABLE, SLOT_LIST, FLAG = 0xC111_0000, 0x120, 0x11C
MANAGER, TYPE_WORD, RING = 0xC222_0000, 0x4142_4344, 0x5_1000
LOADER, BINDER = BASE + 0x200, BASE + 0x400
NAMES = '["FX", "PNO", "ORG", "SY", "SMP"]'
BOOT_DOC = (
    "/// phase `boot` holds 7 messages: 1 FX core 1, 1 FX core 2, 2 PNO core 1,\n"
    "/// 1 PNO core 2, 1 ORG core 1, 1 SY."
)
SOURCES = {
    "route.rs": f"""
pub const CHIP_NAMES: [&str; 5] = {NAMES};
pub const DM_WORDS: u32 = 0x1000;
const SYS_BASE: u32 = 0x3000_0000;
const CORE2_BASE: u32 = 0x3080_0000;
const L2_LOW: u32 = 0x1000_0000;
""",
    "load/boot_log.rs": f'{BOOT_DOC}\n.filter(|l| json_field(l, "phase") == Some("boot"))\n',
    "fw_route/desc.rs": """
pub const L2_BASE: u32 = 0x1000_0000;
const TABLE: std::ops::Range<u32> = 0x1000_0100..0x1000_0800;
const CORE1: u32 = 0x3000_0000;
pub const CORE_SPAN: u32 = 0x0080_0000;
const WNR: u32 = 1 << 1;
const TWOD: u32 = 1 << 26;
""",
    "fw_route/sy.rs": """
pub const SLICE: u32 = 0x6;
pub const CONSUMERS: [(&str, &str, usize); 3] =
    [("pno2", "PNO", 1), ("org1", "ORG", 0), ("org2", "ORG", 1)];
""",
    "sample_bind.rs": f"""
pub const LAYER_TABLE: u32 = {TABLE:#x};
pub const SLOT_LIST: u32 = {SLOT_LIST:#x};
pub const FLAG: u32 = {FLAG:#x};
pub const SAMPLE_MANAGER: u32 = {MANAGER:#x};
pub const SAMPLE_LOADER: u32 = {LOADER:#x};
pub const SAMPLE_BIND: u32 = {BINDER:#x};
pub const SAMPLE_TYPE_WORD: u32 = {TYPE_WORD:#x};
""",
    "live_return.rs": f"""
const LEVEL_RING: std::ops::Range<u32> = {RING:#x}..{RING + 5:#x};
fn f() {{ (0..10).map(|record| record) }}
""",
}


def write_sources(root: Path, edit: tuple[str, str, str] | None = None) -> Path:
    for name, text in SOURCES.items():
        if edit and edit[0] == name:
            assert edit[1] in text
            text = text.replace(edit[1], edit[2])
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding="utf-8")
    return root


def ldr(rd: int, at: int, pool: int) -> int:
    return 0xE59F_0000 | rd << 12 | (pool - at - 8)


def write_fw(fw: Path) -> Path:
    code = bytearray(0x800)

    def put(at: int, *words: int) -> None:
        struct.pack_into(f"<{len(words)}I", code, at, *words)

    put(0x700, TABLE, MANAGER, TYPE_WORD, RING)
    # table user: ldr r1,=TABLE; ldr r2,[r1,r3,lsl #2]; ldr r4,[r2,#SLOT]; ldr r5,[r4]; ldrb
    put(0x100, ldr(1, 0x100, 0x700), 0xE791_2103, 0xE592_4000 | SLOT_LIST, 0xE594_5000)
    put(0x110, 0xE5D2_6000 | FLAG)
    # loader: push; ldr r1,=MANAGER; ldr r3,=TYPE; cmp r2,r3
    put(0x200, 0xE92D_4010, ldr(1, 0x204, 0x704), ldr(3, 0x208, 0x708), 0xE152_0003)
    # binder: push; mov r6,r0; mov r7,r1; ldr r2,=MANAGER; str r3,[r6]
    put(0x400, 0xE92D_4010, 0xE1A0_6000, 0xE1A0_7001, ldr(2, 0x40C, 0x704), 0xE586_3000)
    put(0x500, 0xEB00_0000 | ((0x400 - 0x500 - 8) // 4 & 0xFF_FFFF))  # bl binder
    # ring user: ldr r8,=RING; add r9,r8,r3,asr #1
    put(0x600, ldr(8, 0x600, 0x70C), 0xE088_90C3)
    (fw / "bank0_CODE.bin").parent.mkdir(parents=True, exist_ok=True)
    (fw / "bank0_CODE.bin").write_bytes(code)
    strings = [b"FXFX", b"PNO", b"ORG", b"SY1SY2", b"SMP"]
    bank1 = bytearray(0x100)
    for i, s in enumerate(strings):
        bank1[0x40 + 8 * i : 0x40 + 8 * i + len(s)] = s
        struct.pack_into("<I", bank1, 4 * i, BASE + 0x40 + 8 * i)
    (fw / "bank1_CODE.bin").write_bytes(bank1)
    return fw


def write_lle(lle: Path) -> Path:
    # (comm, chip, path, core, dm word, value)
    rows = [
        (0, "FX", 2, 1, 1, 11),
        (0, "FX", 2, 2, 2, 12),
        (1, "PNO", 2, 1, 3, 13),
        (1, "PNO", 2, 1, 4, 0),
        (1, "PNO", 2, 2, 5, 14),
        (2, "ORG", 2, 1, 6, 15),
        (3, "SY", 1, 0, 7, 16),
    ]
    lines = [
        {
            "phase": "boot",
            "comm": comm,
            "chip": chip,
            "path": path,
            "core": core,
            "w1": hex((0x3080_0000 if core == 2 else 0x3000_0000) + 4 * dm),
            "w2": hex(value),
        }
        for comm, chip, path, core, dm, value in rows
    ]
    lines.append(dict(lines[0], phase="settle 1"))
    rings = {"FX": [], "PNO": [1], "ORG": [0, 1]}
    images = {("FX", 1): (1, 11), ("FX", 2): (2, 12), ("PNO", 1): (3, 13)}
    for chip, cores in rings.items():
        (lle / chip).mkdir(parents=True, exist_ok=True)
        l2 = bytearray(0x1000)
        at = 0x100
        for core in cores or [0]:
            words = 12 if cores else 3
            a, b = 0x1000_0000 + at, 0x1000_0000 + at + 20
            for here, there, dm in ((at, b, 0x40), (at + 20, a, 0x80)):
                target = 0x3000_0000 + core * 0x80_0000 + 4 * dm
                struct.pack_into("<5I", l2, here, there, target, 2, words, 4)
            at += 40
        (lle / chip / "core1_l2.bin").write_bytes(l2)
        for core in (1, 2):
            sram = bytearray(0x100)
            if (chip, core) in images:
                dm, value = images[(chip, core)]
                struct.pack_into("<I", sram, 4 * dm, value)
            (lle / chip / f"core{core}_sram.bin").write_bytes(sram)
    (lle / "boot_log.jsonl").write_text("\n".join(map(json.dumps, lines)), encoding="utf-8")
    return lle


def run(tmp_path: Path, edit: tuple[str, str, str] | None = None) -> dict[str, bool]:
    results = v.run_all(
        write_sources(tmp_path / "src", edit),
        write_lle(tmp_path / "lle"),
        write_fw(tmp_path / "fw"),
    )
    return {r["check"]: r["ok"] for r in results}


def test_synthetic_all_checks_pass(tmp_path: Path) -> None:
    results = run(tmp_path)
    assert len(results) == 15
    assert all(results.values()), results


@pytest.mark.parametrize(
    ("file", "old", "new", "check"),
    [
        ("route.rs", '"FX", "PNO"', '"PNO", "FX"', "CHIP_NAMES_name_array"),
        ("route.rs", "= 0x1000;", "= 0x4;", "DM_WORDS_bounds"),
        ("load/boot_log.rs", 'Some("boot")', 'Some("zzz")', "boot_message_counts"),
        ("load/boot_log.rs", "2 PNO core 1", "3 PNO core 1", "boot_message_counts"),
        ("fw_route/desc.rs", "0x1000_0800", "0x1000_0110", "TABLE_contains_ORG"),
        ("fw_route/sy.rs", '("org1", "ORG", 0)', '("org1", "PNO", 0)', "CONSUMERS_rx_rings"),
        ("sample_bind.rs", f"{TABLE:#x}", f"{TABLE + 4:#x}", "LAYER_TABLE_use"),
        ("sample_bind.rs", f"{SLOT_LIST:#x}", f"{SLOT_LIST + 4:#x}", "LAYER_TABLE_use"),
        ("sample_bind.rs", f"{FLAG:#x}", f"{FLAG - 4:#x}", "LAYER_TABLE_use"),
        ("sample_bind.rs", f"{MANAGER:#x}", f"{MANAGER + 4:#x}", "SAMPLE_LOADER_use"),
        ("sample_bind.rs", f"{LOADER:#x}", f"{LOADER - 4:#x}", "SAMPLE_LOADER_use"),
        ("sample_bind.rs", f"{LOADER:#x}", f"{LOADER + 4:#x}", "SAMPLE_LOADER_use"),
        ("sample_bind.rs", f"{BINDER:#x}", f"{BINDER + 4:#x}", "SAMPLE_BIND_use"),
        ("sample_bind.rs", f"{BINDER:#x}", f"{BINDER - 4:#x}", "SAMPLE_BIND_use"),
        ("sample_bind.rs", f"{TYPE_WORD:#x}", f"{TYPE_WORD + 1:#x}", "SAMPLE_TYPE_WORD_compare"),
        ("live_return.rs", f"= {RING:#x}", f"= {RING + 1:#x}", "LEVEL_RING_base_use"),
        ("live_return.rs", f"..{RING + 5:#x}", f"..{RING + 6:#x}", "LEVEL_RING_len_is_half"),
    ],
)
def test_mutation_causes_failure(tmp_path: Path, file: str, old: str, new: str, check: str) -> None:
    results = run(tmp_path, (file, old, new))
    assert [ok for name, ok in results.items() if name.startswith(check)] == [False]


def test_explicit_missing_flag_exits_2(tmp_path: Path) -> None:
    src = write_sources(tmp_path / "src")
    assert v.main(["--src-dir", str(src), "--lle-dir", str(tmp_path / "none")]) == 2


@pytest.mark.parametrize(("required", "code"), [("0", 0), ("1", 1)])
def test_absent_data(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, required: str, code: int
) -> None:
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", required)
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path / "lle"))
    assert v.main([]) == code


def test_real_images() -> None:
    lle, fw = v.default_dirs()
    if missing := v.missing_files(lle, fw):
        testskip.skip(f"LLE or firmware data absent ({missing[0]}), nord-lle tags not checked")
    assert v.main([]) == 0
