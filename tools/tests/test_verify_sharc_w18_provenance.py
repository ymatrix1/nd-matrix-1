"""Tests for `tools/verify_sharc_w18_provenance.py`."""

from __future__ import annotations

import shutil
import struct
import sys
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1]
REPO = TOOLS.parent
sys.path.insert(0, str(TOOLS))

import verify_sharc_w18_provenance as mod  # noqa: E402


def _make_synth_repo(tmp_path: Path) -> Path:
    for rel in (
        mod.IIR_ACCEL_RS,
        mod.FX_RUN_RS,
        mod.SPORT_RS,
        mod.AUDIO_BUS_NODE_RS,
        mod.SEC_RS,
    ):
        dst = tmp_path / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / rel, dst)
    return tmp_path


def _put_hl(buf: bytearray, off: int, val: int) -> None:
    struct.pack_into("<HH", buf, off, (val >> 16) & 0xFFFF, val & 0xFFFF)


def _put_lh(buf: bytearray, off: int, val: int) -> None:
    struct.pack_into("<HH", buf, off, val & 0xFFFF, (val >> 16) & 0xFFFF)


def _make_synth_lle(tmp_path: Path) -> Path:
    lle = tmp_path / "lle"
    (lle / "img").mkdir(parents=True)
    for chip in ("FX", "PNO", "ORG"):
        (lle / chip).mkdir(parents=True)

    # 1. Synthetic SMP image with 8-channel TCB ring at 0x05878
    smp = bytearray(0x06000)
    for ch in range(8):
        off = mod.SMP_TCB0_FILE_OFFSET + ch * 13 * 4
        nxt = mod.SMP_TCB0_BASE_DM + ((ch + 1) % 8) * 13 + 12
        ciiir = 0xB2073 + ch * 84
        struct.pack_into("<13I", smp, off, nxt, 0x2A, 1, ciiir, 0, 0, 0, 0, 0, 0, 0, 0, 0xB)
    (lle / "img" / "dsp_image_4_SMP.bin").write_bytes(smp)

    # 2. Synthetic FX core1_sram.bin and core2_sram.bin
    fx1 = bytearray(0x270000)
    _put_hl(fx1, 0x24251A, 0xC02C1)
    _put_hl(fx1, 0x2425CC, 0xC0450)
    _put_hl(fx1, 0x2425D2, 0x28300830)
    _put_hl(fx1, 0x242404, 0xC01BC)
    _put_hl(fx1, 0x242634, 0xC04D8)
    _put_lh(fx1, 0x24016E, 0x3108945C)
    _put_hl(fx1, 0x245F9A, 0x3108900C)
    _put_hl(fx1, 0x245E56, 0x31089AF0)
    (lle / "FX" / "core1_sram.bin").write_bytes(fx1)

    fx2 = bytearray(0x270000)
    _put_hl(fx2, 0x2424BA, 0xC02C2)
    _put_hl(fx2, 0x242566, 0xC03D3)
    _put_hl(fx2, 0x24256C, 0x28300830)
    _put_hl(fx2, 0x2423FE, 0xC0180)
    _put_hl(fx2, 0x24258C, 0xC03D7)
    _put_hl(fx2, 0x2425D6, 0x282C0504)
    _put_hl(fx2, 0x2425CE, 0xB0141)
    (lle / "FX" / "core2_sram.bin").write_bytes(fx2)

    # 3. Synthetic FX/core1_l2.bin (2D RX + SPORT3B 10-word ring)
    fx_l2 = bytearray(0x5000)
    for i, va in enumerate(mod.FX_SPORT2D_RX_VAS):
        nxt = mod.FX_SPORT2D_RX_VAS[i ^ 1]
        addr = 0x283006F0 + (i // 2) * 0xA0 if i % 2 == 0 else 0x282C00F0 + (i // 2) * 0xA0
        struct.pack_into(
            "<7I", fx_l2, va - mod.L2_BASE_VA, nxt, addr, 0x04064223, 2, 0x800000, 40, 0xFF800004
        )
    rx_addrs = (
        0x283008D0,
        0x28B008D0,
        0x283008F8,
        0x28B008F8,
        0x282C02D0,
        0x28AC02D0,
        0x282C02F8,
        0x28AC02F8,
    )
    for i, addr in enumerate(rx_addrs):
        va = mod.FX_SPORT3B_DESC_VA + i * 20
        nxt = mod.FX_SPORT3B_DESC_VA + ((i + 1) % 8) * 20
        struct.pack_into("<5I", fx_l2, va - mod.L2_BASE_VA, nxt, addr, 0x00044223, 10, 4)
    (lle / "FX" / "core1_l2.bin").write_bytes(fx_l2)

    # 4. Synthetic PNO/ORG L2 and SRAM
    for chip, vas, base_addr, sctl_va in (
        ("PNO", mod.PNO_SPORT2D_TX_VAS, 0x28AC0000, 0x31089AF0),
        ("ORG", mod.ORG_SPORT2D_TX_VAS, 0x282C0000, 0x31089AD0),
    ):
        l2 = bytearray(0x5000)
        for i, va in enumerate(vas):
            nxt = vas[i ^ 1]
            struct.pack_into(
                "<7I",
                l2,
                va - mod.L2_BASE_VA,
                nxt,
                base_addr + i * 0x40000,
                0x04A64225,
                2,
                0xA0,
                40,
                0xFFFFFF64,
            )
        (lle / chip / "core1_l2.bin").write_bytes(l2)
        sram = bytearray(0x270000)
        _put_lh(sram, 0x24016E, 0x3108945C)
        _put_hl(sram, 0x246760, 0x3108900C)
        _put_hl(sram, 0x2466F6, sctl_va)
        (lle / chip / "core1_sram.bin").write_bytes(sram)

    return lle


def test_synth_repo_and_lle_pass(tmp_path: Path) -> None:
    repo = _make_synth_repo(tmp_path)
    lle = _make_synth_lle(tmp_path)
    rc = mod.main(["--repo-root", str(repo), "--lle-dir", str(lle)])
    assert rc == 0


def test_explicit_missing_lle_dir_fails(tmp_path: Path) -> None:
    rc = mod.main(["--lle-dir", str(tmp_path / "does_not_exist")])
    assert rc == 1


def test_default_absent_lle_dir_skips(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.setattr(mod, "DEFAULT_LLE_DIR", tmp_path / "absent")
    rc = mod.main([])
    assert rc == 0


@pytest.mark.parametrize(
    ("rel", "old", "new", "expect_fail"),
    [
        (
            mod.IIR_ACCEL_RS,
            "const TCB_WORDS: u32 = 13;",
            "const TCB_WORDS: u32 = 14;",
            "iir_accel.smp_tcb_ring",
        ),
        (
            mod.FX_RUN_RS,
            "pub const PING_VALUE: u32 = 0x2830_0830;",
            "pub const PING_VALUE: u32 = 0x2830_0834;",
            "fx_run.FX1.ping_select_and_value",
        ),
        (
            mod.SPORT_RS,
            "const WINDOW_WORDS: u32 = 0x20_0000;",
            "const WINDOW_WORDS: u32 = 0x10_0000;",
            "sport.fx_2d_rx_xmod",
        ),
        (
            mod.AUDIO_BUS_NODE_RS,
            "pub const FX1_SMP_RECEIVE_BASE: u32 = 0xC_0234;",
            "pub const FX1_SMP_RECEIVE_BASE: u32 = 0xC_0235;",
            "audio_bus_node.fx1_smp_receive_ring",
        ),
        (
            mod.SEC_RS,
            "pub const CSID1: u32 = 0x45C;",
            "pub const CSID1: u32 = 0x45D;",
            "sec.fx_core1_refs",
        ),
    ],
)
def test_corrupted_constant_fails_verification(
    tmp_path: Path, rel: Path, old: str, new: str, expect_fail: str
) -> None:
    repo = _make_synth_repo(tmp_path)
    lle = _make_synth_lle(tmp_path)
    target = repo / rel
    text = target.read_text(encoding="utf-8")
    assert old in text
    target.write_text(text.replace(old, new, 1), encoding="utf-8")
    results = mod.run_all(repo, lle)
    failed = {r.name for r in results if not r.ok}
    assert expect_fail in failed
