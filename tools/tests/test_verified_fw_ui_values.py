"""UI and tool values tagged VERIFIED in `crates/`, compared with the ARM image itself.

Reads the Rust source for the values and the unpacked v1.66 `bank0_CODE.bin` (`NS4_FW_DIR`, else
`target/fw_unpacked`; local only, D20) for the evidence, so a changed value fails here.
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

import arm_key_timing as kt  # noqa: E402
import arm_xref as ax  # noqa: E402

BASE = 0xC0000000


def source(path: str) -> str:
    return (ROOT / "crates" / path).read_text(encoding="utf-8")


@pytest.fixture(scope="module")
def code() -> bytes:
    path = Path(os.environ.get("NS4_FW_DIR", ROOT / "target/fw_unpacked")) / "bank0_CODE.bin"
    if not path.exists():
        pytest.skip(f"{path} is not there (local firmware only)")
    return path.read_bytes()


def pool(code: bytes, start: int, end: int) -> set[str]:
    return {s.decode("latin-1") for s in code[start:end].split(b"\0") if s}


def cstring(code: bytes, offset: int) -> str:
    return code[offset : code.index(b"\0", offset)].decode("latin-1")


def number(text: str, name: str) -> int:
    m = re.search(rf"const {name}: \w+ = (0x[0-9A-Fa-f_]+|[0-9_]+)", text)
    assert m, f"{name} not found"
    return int(m[1].replace("_", ""), 0)


def test_the_key_timing_values_are_the_firmware_init_routine(code: bytes) -> None:
    src = source("nord-panel/src/behaviour/firmware.rs")
    defaults = kt.decode_defaults(code)
    assert number(src, "DEFAULT_HOLD_MS") == defaults["hold_ms"]
    assert number(src, "DEFAULT_REPEAT_MS") == defaults["repeat_ms"]
    assert number(src, "POLL_STEP_MS") == kt.POLL_DIVISOR
    table = re.search(r"KEY_TIMINGS[^=]*= \[(.*?)\];", src, re.S)
    assert table
    rows = [tuple(map(int, r)) for r in re.findall(r"\((\d+), (\d+), (\d+)\)", table[1])]
    firmware = {t.key: (t.key, t.hold_ms, t.repeat_ms) for t in kt.decode_table(code)}
    assert sorted(rows) == sorted(firmware.values())

    # the hold thresholds of the mapped controls and of the Morph Assign gesture
    mapped = dict(re.findall(r'"([a-z_.]+)" => (\d+),', src))
    assert {c: firmware[int(k)][1] for c, k in mapped.items()} == {
        "morph.at": 1000,
        "morph.ctrlped": 1000,
        "morph.wheel": 1000,
        "mst_clk.tap_set": 500,
        "transp.on_set": 500,
    }
    gesture = source("nord-panel/src/behaviour/gesture.rs")
    morph = re.search(r"MORPH_KEYS: \[u8; 3\] = \[([\d, ]+)\]", src)
    assert morph
    holds = {firmware[int(k)][1] for k in morph[1].split(",")}
    assert holds == {number(gesture, "HOLD_MS_MORPH")}


@pytest.mark.parametrize(
    ("menu", "start", "end"),
    [("midi.rs", 0x2C2690, 0x2C27BC), ("output.rs", 0x2C21CC, 0x2C22D8)],
)
def test_the_menu_page_titles_are_the_firmware_pool_strings(
    code: bytes, menu: str, start: int, end: int
) -> None:
    titles = re.findall(r'^        title: "([^"]+)",', source(f"nord-panel/src/menus/{menu}"), re.M)
    strings = pool(code, start, end)
    # the all-capitals "... OVERVIEW" pages are the emulator's own summaries
    found = [t for t in titles if not t.endswith("OVERVIEW")]
    assert len(found) >= 5
    assert [t for t in found if t not in strings] == []


def test_the_empty_name_and_the_import_title_are_firmware_strings(code: bytes) -> None:
    nav = source("nord-gui/src/panel/bay_program/nav.rs")
    name = re.search(r'EMPTY_NAME: &str = "([^"]+)"', nav)
    assert name
    assert b"\0" + name[1].encode() + b"\0" in code
    assert b"\0Import into %s\0" in code
    assert "`Import into A:11`" in source("nord-gui/src/panel/bay_program/import.rs")


def test_the_value_formatter_truncates_to_tenths(code: bytes) -> None:
    """Runs `0xC00D9CA4` up to its `sprintf` call and reads the integer and tenth it prints."""
    uc_mod = pytest.importorskip("unicorn")
    from unicorn import arm_const as arm

    entry, sprintf = 0xC00D9CA4, 0xC0257AD4
    ram, stack = 0x10000000, 0x20000000
    uc = uc_mod.Uc(uc_mod.UC_ARCH_ARM, uc_mod.UC_MODE_ARM)
    uc.mem_map(BASE, (len(code) + 0xFFFF) & ~0xFFFF)
    uc.mem_write(BASE, code)
    uc.mem_map(ram, 0x1000)
    uc.mem_map(stack, 0x10000)

    def shown(raw: int, in_max: int, out_max: int) -> tuple[int, int]:
        # object: [this + 4] -> {in_min, in_max, out_min, out_max, flag byte, unit}
        uc.mem_write(ram, struct.pack("<II", 0, ram + 0x100))
        uc.mem_write(ram + 0x100, struct.pack("<6I", 0, in_max, 0, out_max, 0, 0))
        regs = (
            (arm.UC_ARM_REG_R0, ram),
            (arm.UC_ARM_REG_R1, ram + 0x200),
            (arm.UC_ARM_REG_R2, 8),
            (arm.UC_ARM_REG_R3, raw),
            (arm.UC_ARM_REG_SP, stack + 0x8000),
        )
        for reg, value in regs:
            uc.reg_write(reg, value)
        uc.emu_start(entry, sprintf, count=10_000)
        assert uc.reg_read(arm.UC_ARM_REG_PC) == sprintf
        sp = uc.reg_read(arm.UC_ARM_REG_SP)
        whole = uc.reg_read(arm.UC_ARM_REG_R3)
        tenth = struct.unpack("<I", uc.mem_read(sp, 4))[0]
        return whole, tenth

    rounded_differs = 0
    for raw in range(128):
        tenths = raw * 100 // 127
        assert shown(raw, 127, 10) == divmod(tenths, 10), raw
        rounded_differs += tenths != round(raw * 100 / 127)
    assert rounded_differs > 40


def test_the_smp_gate_words_are_the_settle_job_literals(code: bytes) -> None:
    src = source("nord-tools/src/bin/arm_sound_probe/watch.rs")
    words = re.search(r"SMP_GATE_WORDS: \[u32; 4\] = \[([^\]]+)\]", src)
    assert words
    want = {int(w.strip().replace("_", ""), 0) for w in words[1].split(",")}
    literals = set()
    # four `ldr r0, =word; mov r1, #0; bl poke` groups, 16 bytes apart
    for address in range(0xC00ABBE0, 0xC00ABC20, 0x10):
        slot = ax.decode_ldr_literal(ax.word_at(code, address - BASE), address)
        assert slot
        literal = ax.word_at(code, slot - BASE)
        assert ax.word_at(code, address + 4 - BASE) == 0xE3A01000  # mov r1, #0
        assert ax.decode_bl(ax.word_at(code, address + 8 - BASE), address + 8) == 0xC001FFE4
        literals.add(literal)
    assert literals == want


def test_the_key_tracking_words_are_thirds_of_full_tracking(code: bytes) -> None:
    """`kFltKbdTrk` 0..3 in Q31 is `0, -1/3, -2/3, -1`: what `kb_scale` divides by 3."""
    words = struct.unpack_from("<4i", code, 0x2FA178)
    assert [round(-w / 2**31 * 3, 6) for w in words] == [0.0, 1.0, 2.0, 3.0]
    assert "f32::from(kb_track.min(3)) / 3.0" in source("nord-tools/src/bin/synth_env_native.rs")
