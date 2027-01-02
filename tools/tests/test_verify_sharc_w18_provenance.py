"""Tests for `tools/verify_sharc_w18_provenance.py`.

The unit tests use made-up Rust constants, addresses, descriptor layouts and listing lines.
The last test runs the verifier on the real images and skips without them.
"""

from __future__ import annotations

import os
import struct
import sys
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))

import testskip  # noqa: E402
import verify_sharc_w18_provenance as mod  # noqa: E402

FX_RUN = """
pub const FX1: FxCore = FxCore {
    idle_pc: 0x50,
    trigger: 0x111,
    ping_select: 0x112,
    input_base: 0x113,
    out: OutLoc::Fixed(0x114),
};
pub const FX2: FxCore = FxCore {
    idle_pc: 0x60,
    trigger: 0x221,
    ping_select: 0x222,
    input_base: 0x223,
    out: OutLoc::Pointer(0x224),
};
pub const PING_VALUE: u32 = 0x331;
pub const PEER_COUNTER: u32 = 0x332;
pub const SELF_COUNTER: u32 = 0x333;
"""
# made-up window: 0x4000_0000 onwards, 0x1000 words between the two cores
SPORT = """
pub const GLOBAL: Range<u32> = 0x4000_0000..0x4100_0000;
pub const CORE_BASE: [u32; 2] = [0x1000_0000, 0x1000_1000];
const WINDOW_WORDS: u32 = 0x1000;
"""
AUDIO = """
pub const FX1_SMP_RECEIVE_BASE: u32 = 0x700;
        let block = (frame / 2) as u32 * 6;
"""
IIR = """
const TCB_WORDS: u32 = 9;
pub const SECTION_WORDS: u32 = 3;
const MAX_BIQUADS: u32 = 4;
    fn next(&self) -> u32 {
        self.w[1]
    }
    fn coef_index(&self) -> u32 {
        addr(self.w[4])
    }
    fn biquads(&self) -> u32 {
        (self.w[8] & 0x7) + 1
    }
"""
SOURCES = {
    mod.FX_RUN_RS: FX_RUN,
    mod.SPORT_RS: SPORT,
    mod.AUDIO_BUS_NODE_RS: AUDIO,
    mod.IIR_ACCEL_RS: IIR,
}

SITES = {
    "FX1": {
        "image": "a",
        "trigger": [(1, "T {}")],
        "idle_pc": [(2, "J {}")],
        "ping_select": [(3, "S {}")],
        "PING_VALUE": [(4, "V {}")],
        "input_base": [(5, "I {}")],
        "out": ("Fixed", [(6, "O {}")]),
    },
    "FX2": {
        "image": "b",
        "trigger": [(1, "T {}")],
        "idle_pc": [(2, "J {}")],
        "ping_select": [(3, "S {}")],
        "PING_VALUE": [(4, "V {}")],
        "input_base": [(5, "I {}")],
        "out": ("Pointer", [(6, "P {}")]),
        "PEER_COUNTER": [(7, "R {}")],
        "SELF_COUNTER": [(8, "W {}")],
    },
}
LISTING = {
    **{("a", pc): t for pc, t in enumerate(("T 0x111", "J 0x50", "S 0x112"), 1)},
    **{("a", pc): t for pc, t in enumerate(("V 0x331", "I 0x113", "O 0x114"), 4)},
    **{("b", pc): t for pc, t in enumerate(("T 0x221", "J 0x60", "S 0x222"), 1)},
    **{("b", pc): t for pc, t in enumerate(("V 0x331", "I 0x223", "P 0x224"), 4)},
    ("b", 7): "R 0x332",
    ("b", 8): "W 0x333",
    # handshake on the made-up flag cell 0x20: core 1 sees 0x4000_0080, core 2 0x4000_4080
    ("a", 10): "DM(0x20) = R3",
    ("b", 11): "R3 = DM(0x40000080)",
    ("b", 12): "DM(0x20) = R3",
    ("a", 13): "R3 = DM(0x40004080)",
}
RING_VA, RING_COUNT, RX_VA = 0x9000_0100, 6, 0x9000_0400


def _l2() -> bytes:
    l2 = bytearray(0x800)
    first = 0x4000_0000 + 4 * 0x700
    addrs = [first, first + 0x4000, first + 24, first + 0x4000 + 24, 0, 0]
    for i, addr in enumerate(addrs):
        nxt = RING_VA + (i + 1) % RING_COUNT * 20
        struct.pack_into("<5I", l2, 0x100 + 20 * i, nxt, addr, mod.DMA_WNR, 6, 4)
    cfg = mod.DMA_WNR | mod.DMA_TWOD
    struct.pack_into("<5I", l2, 0x400, 0, 0x4000_0400, cfg, 2, 0x4000)
    return bytes(l2)


def _smp() -> bytes:
    smp = bytearray(0x1000)
    for ch in range(3):
        top = 0x100 + (ch + 1) % 3 * 9 + 8
        struct.pack_into(
            "<9I", smp, 4 * (0x100 + ch * 9), 0, top, 0, 0, 0x800 + ch * 12, 0, 0, 0, 3
        )
    return bytes(smp)


@pytest.fixture
def synth(monkeypatch: pytest.MonkeyPatch, tmp_path: Path):
    for rel, text in SOURCES.items():
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_text(text, encoding="utf-8")
    for name, value in (
        ("FX_SITES", SITES),
        ("HANDSHAKE", (("a", 10, "b", 11, 0), ("b", 12, "a", 13, 1))),
        ("FLAG_CELL", 0x20),
        ("L2_BASE", 0x9000_0000),
        ("RING_VA", RING_VA),
        ("RING_COUNT", RING_COUNT),
        ("RX_2D_VAS", (RX_VA,)),
        ("SMP_TCB0_DM", 0x100),
        ("SMP_TCB_COUNT", 3),
        ("FX1_SRAM", "a"),
        ("FX2_SRAM", "b"),
        ("FX1_L2", "l2"),
        ("SMP_SRAM", "smp"),
        ("instruction", lambda image, pc: LISTING.get((image, pc), "")),
    ):
        monkeypatch.setattr(mod, name, value)
    images = {"a": "a", "b": "b", "l2": _l2(), "smp": _smp()}
    return tmp_path, images


def _failed(synth) -> set[str]:
    repo, images = synth
    return {name for name, ok, _ in mod.run_all(repo, images) if not ok}


def test_the_made_up_sources_and_images_pass(synth) -> None:
    assert _failed(synth) == set()


@pytest.mark.parametrize(
    ("rel", "old", "new", "check"),
    [
        (mod.FX_RUN_RS, "input_base: 0x113", "input_base: 0x223", "fx_run.FX1.input_base"),
        (mod.FX_RUN_RS, "OutLoc::Fixed(", "OutLoc::Pointer(", "fx_run.FX1.out"),
        (mod.FX_RUN_RS, "PEER_COUNTER: u32 = 0x332", "PEER_COUNTER: u32 = 0x333", "PEER_COUNTER"),
        (mod.FX_RUN_RS, "idle_pc: 0x60", "idle_pc: 0x61", "fx_run.FX2.idle_pc"),
        (mod.SPORT_RS, "0x4000_0000..", "0x4000_0004..", "sport.geometry"),
        (mod.SPORT_RS, "0x1000_1000]", "0x1000_1001]", "sport.handshake_core2"),
        (mod.SPORT_RS, "WINDOW_WORDS: u32 = 0x1000", "WINDOW_WORDS: u32 = 0x800", "sport.geometry"),
        (mod.AUDIO_BUS_NODE_RS, "0x700", "0x701", "audio_bus_node.fx1_smp_receive_ring"),
        (mod.AUDIO_BUS_NODE_RS, "* 6;", "* 7;", "audio_bus_node.fx1_smp_receive_ring"),
        (mod.IIR_ACCEL_RS, "TCB_WORDS: u32 = 9", "TCB_WORDS: u32 = 10", "iir_accel"),
        (mod.IIR_ACCEL_RS, "SECTION_WORDS: u32 = 3", "SECTION_WORDS: u32 = 4", "iir_accel"),
        (mod.IIR_ACCEL_RS, "self.w[1]", "self.w[2]", "iir_accel"),
        (mod.IIR_ACCEL_RS, "addr(self.w[4])", "addr(self.w[3])", "iir_accel"),
        (mod.IIR_ACCEL_RS, "self.w[8] & 0x7", "self.w[7] & 0x7", "iir_accel"),
    ],
)
def test_a_changed_rust_value_fails(synth, rel: Path, old: str, new: str, check: str) -> None:
    path = synth[0] / rel
    text = path.read_text(encoding="utf-8")
    assert text.count(old) == 1
    path.write_text(text.replace(old, new), encoding="utf-8")
    assert any(check in name for name in _failed(synth))


def test_moving_the_window_base_and_the_receive_base_together_fails(synth) -> None:
    for rel, old, new in (
        (mod.SPORT_RS, "0x4000_0000..", "0x4000_0100.."),
        (mod.SPORT_RS, "[0x1000_0000, 0x1000_1000]", "[0x1000_0040, 0x1000_1040]"),
        (mod.AUDIO_BUS_NODE_RS, "0x700", "0x6C0"),
    ):
        path = synth[0] / rel
        path.write_text(path.read_text(encoding="utf-8").replace(old, new), encoding="utf-8")
    assert _failed(synth) == {"sport.handshake_core1", "sport.handshake_core2"}


def test_instruction_text_of_a_made_up_load() -> None:
    # Type 17a: a universal register code, then the 32 bit immediate, high parcel first
    image = bytearray(16)
    struct.pack_into("<3H", image, 2 * 4, 0x0F00, 0x0012, 0x3456)
    assert mod.instruction(bytes(image), 4) == "R0 = 0x123456"


def test_too_few_dsp_images_are_refused() -> None:
    with pytest.raises(ValueError, match="DSP images"):
        mod.build_images(bytes(0x1000))


def test_without_data_it_says_skipped_and_fails_when_images_are_required(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(mod, "CODE_BIN", tmp_path / "absent.bin")
    monkeypatch.delenv("NS4_LLE_DIR", raising=False)
    monkeypatch.delenv("NS4_REQUIRE_IMAGES", raising=False)
    assert mod.main([]) == 0
    assert "SKIPPED" in capsys.readouterr().out
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert mod.main([]) == 1


def test_an_image_directory_without_the_files_fails(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    assert mod.main(["--lle-dir", str(tmp_path)]) == 1
    monkeypatch.setenv("NS4_LLE_DIR", str(tmp_path / "absent"))
    assert mod.main([]) == 1


def test_the_real_images_agree_with_the_rust_source() -> None:
    if not os.environ.get("NS4_LLE_DIR") and not mod.CODE_BIN.is_file():
        testskip.skip("no NS4_LLE_DIR and no target/fw_unpacked/bank0_CODE.bin")
    assert mod.main([]) == 0
