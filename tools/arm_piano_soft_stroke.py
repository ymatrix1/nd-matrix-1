#!/usr/bin/env python3
"""The stroke position of the Soft timbre on acoustic pianos (timbre mode `0x19`), on the ARM.

The voice frame builder `0xC00AA520` adds to the velocity position `T` of a timbre mode
`0x10..=0x1A` the term `max(0, P[mode] - (T >> 1))` (result capped at 200). This runs note-ons
with the mode forced and reports the position the stroke selector reads (`[voice + 0x24]`), the
level index `X` (`[voice + 0x28]`) and the level calls, to check the engine port
(`piano/soft_stroke.rs`).

    python tools/arm_piano_soft_stroke.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

FRAME_BUILDER_RETURN = 0xC00AA71C
# VERIFIED (disassembly `0xC00AA774..0xC00AA7A4`): 11 words, one per mode `0x10..=0x1A`.
POSITION_WORDS = 0xC02A1D5C
FIRST_MODE, MODE_COUNT = 0x10, 11
T_MAX = 200
SOFT_MODE = 0x19


def position_words(code: bytes, base: int = 0xC0000000) -> list[int]:
    """The per-mode position word of an unpacked `bank0_CODE`."""
    return list(struct.unpack_from(f"<{MODE_COUNT}i", code, POSITION_WORDS - base))


def raised_position(t: int, word: int) -> int:
    """The position the firmware selects the stroke with, for the position `t` of the velocity."""
    return min(T_MAX, t + max(0, word - (t >> 1)))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--note", type=int, default=60)
    ap.add_argument("--velocities", type=int, nargs="+", default=[1, 30, 64, 80, 100, 127])
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_piano_timbre as pt
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    words = position_words(ns.image.read_bytes())
    print(f"position words of modes 0x10..0x1A: {words}")
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    objs: dict[int, None] = {}

    def on_retarget(uc, *_) -> None:  # noqa: ANN001
        objs[emu.read32(emu.read32(uc.reg_read(pt.REG_R0) + 0xC) + 0x390)] = None

    handle = emu.uc.hook_add(
        UC_HOOK_CODE, on_retarget, begin=pt.KEQ_RETARGET, end=pt.KEQ_RETARGET + 4
    )
    for store in (s for s in ec.find_stores(emu) if s.kind == "piano"):
        ec.apply_value(emu, store.address, pt.EDIT_KEQ, 1, window=1000)
    emu.uc.hook_del(handle)
    rig.tick(2)
    blob = ast.snapshot(emu)
    built: list[tuple[int, int]] = []
    emu.uc.hook_add(
        UC_HOOK_CODE,
        lambda uc, *_: built.append(
            (
                emu.read32(uc.reg_read(pt.REG_R0 + 4) + 0x24),
                emu.read32(uc.reg_read(pt.REG_R0 + 4) + 0x28),
            )
        ),
        begin=FRAME_BUILDER_RETURN,
        end=FRAME_BUILDER_RETURN,
    )
    calls = pl.hook_level_calls(emu)
    print("velocity mode: [(position, X)] level-calls[(x, rec5e, out)]")
    for velocity in ns.velocities:
        for mode in (0, 0x10, SOFT_MODE):
            ast.restore(emu, blob)
            built.clear()
            calls.clear()
            for obj in objs:
                emu.write32(obj + 0x58, mode)
                emu.write32(obj + 0x5C, mode)
            rig.send(kd.note_on(ns.note, velocity))
            rig.tick(30)
            print(f"{velocity} {mode:#x}: {built} {[(c.x, c.rec5e, c.out) for c in calls]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
