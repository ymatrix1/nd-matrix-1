"""Tests for tools/verify_nord_arm_provenance.py. All fixture values and layouts are made up."""

from __future__ import annotations

import struct
from pathlib import Path

import arm_layout
import pytest
import testskip
import verify_nord_arm_provenance as v

BASE = v.LOAD_BASE
PROBE = BASE + 0x200
UART, IRQ = 0x0123_4000, 33
ADDRS = {"main_loop": 0xC000_1000, "wait_loop_start": 0xC000_2000, "wait_loop_end": 0xC000_2040}
INIT = [0xC000_0040, 0xC000_0080, 0xC000_00C0, 0xC000_0100]

FLASH = f"""
/// The ARM probe (`{PROBE:#x}`) accepts manufacturer `0x31` or `0x32`, then device byte `0x41` or
/// `0x42`, and for `0x41` a family byte at `0xE` of `0x51` or `0x52`.
pub const AUTOSELECT: [(u32, u32); 4] = [(0, 0x31), (1, 0x41), (0xE, 0x52), (0xF, 0x05)];
"""


def layout_block(name: str, code_len: int, code_hash: int) -> str:
    init = ", ".join(f"{a:#x}" for a in INIT)
    return f"""pub const {name}: Layout = Layout {{
    version: 7,
    image_len: {code_len},
    image_hash: {code_hash:#x},
    main_loop: {ADDRS["main_loop"]:#x},
    init_array: [{init}],
    wait_loop: ({ADDRS["wait_loop_start"]:#x}, {ADDRS["wait_loop_end"]:#x}),
}};
"""


def code_image() -> bytes:
    code = bytearray(0x400)

    def put(at: int, *words: int) -> None:
        struct.pack_into(f"<{len(words)}I", code, at, *words)

    # ldr r2,=UART; mov r6,#IRQ; str r2,[r7]; str r6,[r7,#4]; literal at 0x140
    put(0x100, 0xE59F_2038, 0xE3A0_6000 | IRQ, 0xE587_2000, 0xE587_6004)
    put(0x140, UART)

    def read(mov: int) -> tuple[int, ...]:
        return (0xE598_701C, mov, 0xE1A0_000B, 0xE12F_FF37)  # slot +28; r1; r0; blx r7

    def cmp(rn: int, value: int, eq: bool = False) -> int:
        return (0x0350_0000 if eq else 0xE350_0000) | rn << 16 | value

    probe = [0xE92D_4040, cmp(7, 0), 0x0AFF_FFFF]  # push; cmp r7,#0; beq next
    probe += [*read(0xE1A0_1007), cmp(0, 0x31), cmp(0, 0x32)]
    probe += [*read(0xE3A0_1001), cmp(0, 0x41), cmp(0, 0x42)]
    probe += [*read(0xE3A0_100E), 0xE1A0_9000]  # mov r9,r0
    probe += [*read(0xE3A0_100F)]
    probe += [cmp(8, 0), cmp(9, 0x51, True), 0x0A00_0005]  # beq over the fall through
    probe += [cmp(8, 0), cmp(9, 0x52, True), 0x1A00_0009]  # bne: fail
    probe += [cmp(1, 0), cmp(0, 0x05, True), 0xEA00_0007]
    probe += [0xE1A0_0000]
    probe += [cmp(1, 0), cmp(0, 0x05, True), 0xEA00_0003]
    probe += [0xE92D_4000]  # next function
    put(PROBE - BASE, *probe)
    return bytes(code)


def write_sources(root: Path, edit: tuple[str, str, str] | None = None) -> Path:
    code = code_image()
    sources = {
        "layout/known.rs": layout_block("V166", len(code), v.fnv1a64(code))
        + layout_block("V168", len(code), 1),
        "layout/discover.rs": f"pub const INIT_ENTRY: u32 = {INIT[0]:#x};\n",
        "flash_dev.rs": FLASH,
        "uart.rs": (f"pub const UART2_BASE: u32 = {UART:#x};\npub const UART2_IRQ: u32 = {IRQ};\n"),
    }
    for name, text in sources.items():
        if edit and edit[0] == name:
            assert edit[1] in text
            text = text.replace(edit[1], edit[2], 1)
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding="utf-8")
    return root


@pytest.fixture
def run(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    found = {"main_loop": ADDRS["main_loop"], "wait_start": ADDRS["wait_loop_start"]}
    found["wait_end"] = ADDRS["wait_loop_end"]
    found.update({f"init_array{i}": a for i, a in enumerate(INIT)})
    monkeypatch.setattr(arm_layout, "discover", lambda _code: arm_layout.Discovery(found))

    def checks(edit: tuple[str, str, str] | None = None) -> dict[str, bool]:
        consts = v.parse_constants(write_sources(tmp_path / "src", edit))
        return {name: ok for name, ok, _ in v.run_code(consts, code_image())}

    return checks


def test_synthetic_checks_pass(run) -> None:
    results = run()
    assert len(results) == 7
    assert all(results.values()), results


@pytest.mark.parametrize(
    ("file", "old", "new", "check"),
    [
        ("layout/known.rs", "image_len: 1024", "image_len: 1028", "v166_image_len"),
        ("layout/known.rs", "image_hash: 0x", "image_hash: 0x1", "v166_image_hash"),
        ("layout/known.rs", "0xc0001000", "0xc0001004", "v166_addresses"),
        ("layout/known.rs", "0xc0002040", "0xc0002044", "v166_addresses"),
        ("layout/discover.rs", "0xc0000040", "0xc0000044", "init_entry_heads_init_array"),
        ("uart.rs", f"{UART:#x}", f"{UART + 4:#x}", "uart2_driver_object"),
        ("uart.rs", f"= {IRQ}", f"= {IRQ + 1}", "uart2_driver_object"),
        ("flash_dev.rs", "`0x32`", "`0x33`", "autoselect_listed"),
        ("flash_dev.rs", f"`{PROBE:#x}`", f"`{PROBE + 4:#x}`", "autoselect_listed"),
        ("flash_dev.rs", "or\n/// `0x42`", "or\n/// `0x43`", "autoselect_listed"),
        ("flash_dev.rs", "or `0x52`", "or `0x53`", "autoselect_listed"),
        ("flash_dev.rs", "(0, 0x31)", "(0, 0x41)", "autoselect_pairs"),
        ("flash_dev.rs", "(1, 0x41)", "(1, 0x31)", "autoselect_pairs"),
        ("flash_dev.rs", "(0xE, 0x52)", "(0xE, 0x53)", "autoselect_pairs"),
        ("flash_dev.rs", "(0xF, 0x05)", "(0xF, 0x99)", "autoselect_pairs"),
        ("flash_dev.rs", "(0xF, 0x05)", "(0xC, 0x05)", "autoselect_pairs"),
    ],
)
def test_mutation_causes_failure(run, file: str, old: str, new: str, check: str) -> None:
    assert run((file, old, new))[check] is False


def test_recorded_map_disagreement_fails(tmp_path: Path) -> None:
    consts = v.parse_constants()
    assert v.check_addr_csv(consts, v.ADDR_CSV)[0][1] is True
    consts["v168"]["addrs"]["main_loop"] += 4
    assert v.check_addr_csv(consts, v.ADDR_CSV)[0][1] is False


def test_wrong_code_flag_exits_2(tmp_path: Path) -> None:
    assert v.main(["--code", str(tmp_path / "none.bin")]) == 2


@pytest.mark.parametrize(("required", "code"), [("0", 0), ("1", 1)])
def test_absent_image(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, required: str, code: int
) -> None:
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", required)
    monkeypatch.setenv("NS4_ARM_CODE_166", str(tmp_path / "none.bin"))
    assert v.main([]) == code


def test_real_image() -> None:
    if not v.default_code().is_file():
        testskip.skip("v1.66 bank0_CODE.bin absent, nord-arm tags not checked")
    assert v.main([]) == 0
