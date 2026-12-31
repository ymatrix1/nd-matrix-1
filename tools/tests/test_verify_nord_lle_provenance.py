"""Tests for tools/verify_nord_lle_provenance.py (positive, mutation, SKIP, and error paths)."""

from __future__ import annotations

import json
import struct
from pathlib import Path

import pytest
import verify_nord_lle_provenance as v


def _write_synthetic_sources(
    src_dir: Path,
    *,
    chip_names: str = '["FX", "PNO", "ORG", "SY", "SMP"]',
    dm_words: str = "0x10_0000",
    table_end: str = "0x2001_0000",
    sy_slice: str = "0x28",
    layer_table: str = "0xC000_0100",
    loader_addr: str = "0xC000_0000",
    piano_stride: str = "0x176C0",
    pump_vtable: str = "0xC000_0040",
    level_start: str = "0x9_2772",
) -> None:
    src_dir.mkdir(parents=True, exist_ok=True)
    (src_dir / "fw_route").mkdir(parents=True, exist_ok=True)
    (src_dir / "route.rs").write_text(
        f"""
pub const CHIP_NAMES: [&str; 5] = {chip_names};
pub const DM_WORDS: u32 = {dm_words};
const SYS_BASE: u32 = 0x2800_0000;
const CORE2_BASE: u32 = 0x2880_0000;
const L2_LOW: u32 = 0x2000_0000;
""",
        encoding="utf-8",
    )
    (src_dir / "fw_route" / "desc.rs").write_text(
        f"""
pub const L2_BASE: u32 = 0x2000_0000;
const TABLE: std::ops::Range<u32> = 0x2000_4000..{table_end};
const CORE1: u32 = 0x2800_0000;
pub const CORE_SPAN: u32 = 0x0080_0000;
const WNR: u32 = 1 << 1;
const TWOD: u32 = 1 << 26;
""",
        encoding="utf-8",
    )
    (src_dir / "fw_route" / "sy.rs").write_text(
        f"""
pub const SLICE: u32 = {sy_slice};
pub const CONSUMERS: [(&str, &str, usize); 3] =
    [("pno2", "PNO", 1), ("org1", "ORG", 0), ("org2", "ORG", 1)];
""",
        encoding="utf-8",
    )
    (src_dir / "sample_bind.rs").write_text(
        f"""
pub const LAYER_TABLE: u32 = {layer_table};
pub const SAMPLE_MANAGER: u32 = 0xC000_0104;
pub const SAMPLE_LOADER: u32 = {loader_addr};
pub const SAMPLE_BIND: u32 = 0xC000_0008;
pub const SAMPLE_TYPE_WORD: u32 = 0x6E73_6D70;
""",
        encoding="utf-8",
    )
    (src_dir / "sound_bind.rs").write_text(
        f"""
const PIANO_CORE_STRIDE: u32 = {piano_stride};
""",
        encoding="utf-8",
    )
    (src_dir / "fx_install_at.rs").write_text(
        f"""
pub const PUMP_VTABLE: u32 = {pump_vtable};
pub const PUMP_FN: u32 = 0xC000_0010;
""",
        encoding="utf-8",
    )
    (src_dir / "live_return.rs").write_text(
        f"""
const LEVEL_RING: std::ops::Range<u32> = {level_start}..0x9_27AB;
""",
        encoding="utf-8",
    )
    (src_dir / "tick_budget.rs").write_text(
        """
pub const CPU_HZ: u64 = 456_000_000;
""",
        encoding="utf-8",
    )


def _pack_1d_desc(next_addr: int, target_byte: int, xcnt: int, is_rx: bool = True) -> bytes:
    cfg = (1 << 1) if is_rx else 0
    return struct.pack("<5I", next_addr, target_byte, cfg, xcnt, 4)


def _write_synthetic_lle(lle_dir: Path) -> None:
    lle_dir.mkdir(parents=True, exist_ok=True)
    # boot_log.jsonl with matching initial DM words and 290 SY messages
    lines = [
        {
            "phase": "boot",
            "comm": 0,
            "chip": "FX",
            "path": 2,
            "core": 1,
            "w1": "0x28000010",
            "w2": "0x11111111",
        },
        {
            "phase": "boot",
            "comm": 0,
            "chip": "FX",
            "path": 2,
            "core": 2,
            "w1": "0x28800010",
            "w2": "0x22222222",
        },
        {
            "phase": "boot",
            "comm": 1,
            "chip": "PNO",
            "path": 2,
            "core": 1,
            "w1": "0x28000020",
            "w2": "0x33333333",
        },
        {
            "phase": "boot",
            "comm": 2,
            "chip": "ORG",
            "path": 2,
            "core": 1,
            "w1": "0x28000010",
            "w2": "0x44444444",
        },
        {
            "phase": "boot",
            "comm": 4,
            "chip": "SMP",
            "path": 1,
            "core": 0,
            "w1": "0x00092518",
            "w2": "0x00000001",
        },
        {
            "phase": "settle",
            "comm": 9,
            "chip": "BAD",
            "path": 9,
            "core": 0,
            "w1": "0xFFFFFFFF",
            "w2": "0x0",
        },
    ]
    for _ in range(290):
        lines.append(
            {
                "phase": "boot",
                "comm": 3,
                "chip": "SY",
                "path": 1,
                "core": 0,
                "w1": "0x00090000",
                "w2": "0x1",
            }
        )
    (lle_dir / "boot_log.jsonl").write_text(
        "\n".join(json.dumps(x) for x in lines) + "\n", encoding="utf-8"
    )

    for chip, core, off, val in [
        ("FX", 1, 0x10, 0x11111111),
        ("FX", 2, 0x10, 0x22222222),
        ("PNO", 1, 0x20, 0x33333333),
        ("PNO", 2, 0x10, 0x44444444),
        ("ORG", 1, 0x10, 0x44444444),
        ("ORG", 2, 0x10, 0x44444444),
    ]:
        d = lle_dir / chip
        d.mkdir(parents=True, exist_ok=True)
        buf = bytearray(0x100)
        struct.pack_into("<I", buf, off, val)
        (d / f"core{core}_sram.bin").write_bytes(buf)

    # Synthetic L2 descriptor images (64 KiB each, table at +0x4000)
    def make_l2(pairs: list[tuple[int, int, int]]) -> bytes:
        buf = bytearray(0x10000)
        at = 0x4000
        for core_idx, dm_byte, xcnt in pairs:
            a = 0x2000_0000 + at
            b = a + 20
            target = 0x2800_0000 + core_idx * 0x0080_0000 + dm_byte
            buf[at : at + 20] = _pack_1d_desc(b, target, xcnt)
            buf[at + 20 : at + 40] = _pack_1d_desc(a, target + 0x100, xcnt)
            at += 40
        return bytes(buf)

    (lle_dir / "FX" / "core1_l2.bin").write_bytes(make_l2([(0, 0x1000, 10)]))
    (lle_dir / "PNO" / "core1_l2.bin").write_bytes(make_l2([(1, 0x1000, 80)]))
    (lle_dir / "ORG" / "core1_l2.bin").write_bytes(make_l2([(0, 0x1000, 80), (1, 0x1000, 80)]))


def _write_synthetic_fw(fw_dir: Path) -> None:
    fw_dir.mkdir(parents=True, exist_ok=True)
    buf = bytearray(0x400)
    # Valid ARM STMFD sp! prologues at 0x00, 0x08, 0x10
    for off in (0x00, 0x08, 0x10):
        struct.pack_into("<I", buf, off, 0xE92D_4FF0)
    # PUMP_VTABLE at 0x40: 4 code pointers inside bank0_CODE.bin
    struct.pack_into("<4I", buf, 0x40, 0xC000_0000, 0xC000_0008, 0xC000_0010, 0xC000_0020)
    # Literals at 0x100+
    lits = [
        0xC000_0100,  # LAYER_TABLE
        0xC000_0104,  # SAMPLE_MANAGER
        0x6E73_6D70,  # SAMPLE_TYPE_WORD
        0x0001_76C0,  # PIANO_CORE_STRIDE
        0xC000_0040,  # PUMP_VTABLE
        0x0009_2772,  # LEVEL_RING.start
        456_000_000,  # CPU_HZ
        228_000_000,  # CPU_HZ / 2
    ]
    for i, val in enumerate(lits):
        struct.pack_into("<I", buf, 0x100 + 4 * i, val)
    (fw_dir / "bank0_CODE.bin").write_bytes(buf)


def test_synthetic_all_checks_pass(tmp_path: Path) -> None:
    src, lle, fw = tmp_path / "src", tmp_path / "lle", tmp_path / "fw"
    _write_synthetic_sources(src)
    _write_synthetic_lle(lle)
    _write_synthetic_fw(fw)
    results = v.run_all(src, lle, fw)
    assert len(results) == 20
    assert all(r["ok"] for r in results), [r for r in results if not r["ok"]]


@pytest.mark.parametrize(
    ("mut_kwargs", "expected_fail"),
    [
        ({"chip_names": '["WRONG", "PNO", "ORG", "SY", "SMP"]'}, "CHIP_NAMES_and_paths"),
        ({"dm_words": "0x0001"}, "DM_WORDS_bounds"),
        ({"table_end": "0x2000_4010"}, "TABLE_bounds_FX"),
        ({"sy_slice": "0x10"}, "CONSUMERS_rx_ring_pno2"),
        ({"layer_table": "0xDEAD_BEEF"}, "LAYER_TABLE_literal"),
        ({"loader_addr": "0xC000_0020"}, "SAMPLE_LOADER_prologue"),
        ({"piano_stride": "0x99999"}, "PIANO_CORE_STRIDE_literal"),
        ({"pump_vtable": "0xC000_0200"}, "PUMP_VTABLE_literal_and_ptrs"),
        ({"level_start": "0x9_2700"}, "LEVEL_RING_start_literal"),
    ],
)
def test_mutation_causes_failure(
    tmp_path: Path, mut_kwargs: dict[str, str], expected_fail: str
) -> None:
    src, lle, fw = tmp_path / "src", tmp_path / "lle", tmp_path / "fw"
    _write_synthetic_sources(src, **mut_kwargs)
    _write_synthetic_lle(lle)
    _write_synthetic_fw(fw)
    results = {r["check"]: r for r in v.run_all(src, lle, fw)}
    assert expected_fail in results
    assert not results[expected_fail]["ok"]


def test_explicit_missing_flags_exit_nonzero(tmp_path: Path) -> None:
    src = tmp_path / "src"
    _write_synthetic_sources(src)
    with pytest.raises(SystemExit) as exc:
        v.main(
            [
                "--src-dir",
                str(src),
                "--lle-dir",
                str(tmp_path / "missing_lle"),
                "--fw-dir",
                str(tmp_path / "missing_fw"),
            ]
        )
    assert exc.value.code != 0


def test_skip_when_default_paths_absent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    src = tmp_path / "src"
    _write_synthetic_sources(src)
    monkeypatch.setattr(v, "DEFAULT_LLE_DIR", tmp_path / "no_lle1")
    monkeypatch.setattr(v, "MAIN_REPO_LLE_DIR", tmp_path / "no_lle2")
    monkeypatch.setattr(v, "DEFAULT_FW_DIR", tmp_path / "no_fw1")
    monkeypatch.setattr(v, "MAIN_REPO_FW_DIR", tmp_path / "no_fw2")
    rc = v.main(["--src-dir", str(src)])
    assert rc == 0
    assert "SKIP:" in capsys.readouterr().out
