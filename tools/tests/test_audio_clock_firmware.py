"""The constants of `crates/nord-sharc/src/audio_clock.rs` against the OS images themselves.

Reads the Rust source for the values and the unpacked `bank0_CODE.bin` (`NS4_FW_DIR`, else
`target/fw_unpacked`; local only, D20) for the evidence, so a changed constant fails here.
Skips without the image.
"""

import os
import re
import struct
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import arm_spi_users as spi  # noqa: E402
import audio_clock as a  # noqa: E402
import dsp_frame_rate as d  # noqa: E402
import ns4_dsp_images as images  # noqa: E402
import ns4_dsp_ldr as ldr  # noqa: E402
import testskip  # noqa: E402

SOURCE = (ROOT / "crates/nord-sharc/src/audio_clock.rs").read_text(encoding="utf-8")


def constant(name: str) -> float:
    m = re.search(rf"pub const {name}: \w+ = (0x[0-9A-Fa-f_]+|[0-9_.e]+);", SOURCE)
    assert m, f"{name} not found"
    text = m[1].replace("_", "")
    return int(text, 16) if text.startswith("0x") else float(text)


@pytest.fixture(scope="module")
def code() -> bytes:
    root = Path(os.environ.get("NS4_FW_DIR", ROOT / "target/fw_unpacked"))
    path = root / "bank0_CODE.bin"
    if not path.exists():
        testskip.skip(f"{path} is not there (local firmware only)")
    return path.read_bytes()


@pytest.fixture(scope="module")
def dsp(code: bytes) -> list[bytes]:
    """The five DSP images in download order: FX, PNO, ORG, SY1SY2, SMP."""
    chain = images.find_chain(code)
    assert len(chain) == 5
    return [code[off : off + length] for off, length in chain]


def sram(image: bytes) -> list[bytearray]:
    blocks, _ = ldr.parse_blocks(image)
    return [ldr.sram_image(image, core) for core in ldr.split_cores(blocks)]


def test_the_frame_rate_is_the_float_literal_of_the_arm_image(code: bytes) -> None:
    rate = constant("MASTER_CLOCK_HZ") / constant("FRAME_DIVISOR")
    word = struct.unpack("<I", struct.pack("<f", rate))[0]
    assert struct.pack("<f", rate) == struct.pack("<I", 0x47298A58)
    assert len(a.word_hits(code, word)) == 3
    assert [name for _, name in d.find_literals(code)].count("fs") == 3


def test_the_2148x_pll_fields_are_those_of_the_boot_kernels(dsp: list[bytes]) -> None:
    sy, smp = dsp[3][: a.KERNEL_BYTES], dsp[4][: a.KERNEL_BYTES]
    assert sy == smp
    program = a.pmctl_program(sy)
    assert program.pllm == constant("PLL2148X_PLLM")
    # PLLD4 is bit 6 and PLLD8 bit 7 of PMCTL, both clear is the divider 2
    plld = {0: 2, 1: 4, 2: 8, 3: 16}[(program.final >> 6) & 3]
    assert plld == constant("PLL2148X_PLLD")
    assert program.final >> 8 & 1 == 0, "INDIV"


def test_every_2157x_core_stores_the_cgu_multiplier(dsp: list[bytes]) -> None:
    cores = [c for image in dsp[:3] for c in sram(image)]
    assert len(cores) == 6
    for core in cores:
        found = a.cgu_ctl_values(bytes(core))
        assert found
        assert {a.msel(value) for _, value in found} == {constant("CGU_MSEL_2157X")}


def test_the_pass_timer_count_is_the_tcount_load_of_four_cores(dsp: list[bytes]) -> None:
    # `TCOUNT = imm16` is the 32-bit Type 17b word 0x0FEF, imm16 (TCOUNT is universal register 0x6F)
    word = struct.pack("<HH", 0x0FEF, int(constant("PASS_TIMER_TCOUNT")))
    fx, pno, org = (sram(image) for image in dsp[:3])
    for core in (fx[0], pno[0], pno[1], org[0]):
        assert any(core[i : i + 4] == word for i in range(0x240000, 0x2A0000, 2))


def test_every_spi_port_user_and_format_set_up_is_a_dsp_link_or_the_scanner(code: bytes) -> None:
    """OQ45 b (docs/research/audio-clock.md s11), v1.66 addresses or their v1.68 counterparts."""
    u = spi.spi_users(code)
    by_version = {
        # ctor: port users (path 1 DSPs, path 2 DSPs, DSP download, scanner)
        0xC00655D4: [0xC0067950, 0xC0067D40, 0xC0068138, 0xC00686F8],
        0xC0065620: [0xC006799C, 0xC0067D8C, 0xC0068184, 0xC0068744],
    }
    assert u.port_users == by_version[u.port_ctor]
    path1, _, _, scanner = u.port_users
    assert len(u.formats) == 3
    # the download routine is a method, reached through a vtable; the DSP reads are 0xC00117E8..
    reads = {0xC00117E8, 0xC00119A4, 0xC0011B60, 0xC0064E7C}
    reads_168 = {0xC0011854, 0xC0011A10, 0xC0011BCC, 0xC0064EC8}
    dsp_link = reads if u.port_ctor == 0xC00655D4 else reads_168
    board_init = {0xC024B484, 0xC024B7EC}
    for setter, users in u.formats.items():
        assert set(users) <= dsp_link | {path1, scanner} | board_init, hex(setter)


def test_no_tone_chip_image_addresses_a_twi_or_a_master_capable_spi0_or_spi1(
    dsp: list[bytes],
) -> None:
    for image in dsp[:3]:
        cores = sram(image)
        found = [a.serial_block_refs(bytes(c)) for c in cores]
        assert {name for refs in found for name in refs} == {"SPI2"}
