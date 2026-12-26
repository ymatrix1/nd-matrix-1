#!/usr/bin/env python3
"""The LFO words the ARM writes for the four Farfisa vibrato types, and the golden LFO values.

The organ handler reads edit `0x16A` (values 0..3) and jumps through a four entry table
(`ARM_DISPATCH`): each case writes the depth of the Farfisa generator's LFO (`DM 0xC27D7`, 0 while
the layer's vibrato is off) and its rate (`DM 0xC27D6`). `arm` runs that dispatch in the emulator
with a fake object and compares the words with `words()`; `golden` prints the step multipliers of
the bit-exact generator model (`organ_farfisa_ref.py`) for the Rust test. Research:
`docs/research/organ-farfisa-vibrato.md`. The addresses are OS v1.66.

    uv run --with unicorn python tools/arm_farfisa_vibrato.py arm \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin
    python tools/arm_farfisa_vibrato.py golden
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import organ_farfisa_ref as fr

ARM_DISPATCH = 0xC0120AC4  # `ldrls pc, [pc, r0, lsl #2]` on the value of edit 0x16A
ARM_EXIT = 0xC01200A4  # every case leaves here
OBJECT_FIELD = 0xB4  # [r4 + 0xB4] = the layer's vibrato state; its byte 1 is the enable
# rate and depth words: bit 0 of the type picks the rate, bit 1 the depth
RATE_WORDS = (0x000F_1900, 0x0011_8300)
DEPTH_WORDS = (0x0160_0900, 0x02C3_DB00)
GOLDEN_CALLS = (1, 500, 1_000, 2_000, 3_000, 4_500)


def words(kind: int, enabled: bool) -> dict[int, int]:
    """`{DM word: value}` of program type `kind` (0..=3)."""
    return {
        fr.LFO_RATE: RATE_WORDS[kind & 1],
        fr.LFO_DEPTH: DEPTH_WORDS[kind >> 1] if enabled else 0,
    }


def multipliers(kind: int, calls: tuple[int, ...] = GOLDEN_CALLS) -> list[int]:
    """The step multiplier word `K` of lane x after each of `calls` calls, vibrato on."""
    m = fr.Mem(fr.closed_form_inputs(rate=RATE_WORDS[kind & 1], depth=DEPTH_WORDS[kind >> 1]))
    out = []
    for n in range(1, max(calls) + 1):
        k = fr.lfo_multiplier(m)[0]
        if n in calls:
            out.append(k)
    return out


def cmd_arm(a: argparse.Namespace) -> int:  # pragma: no cover - needs the firmware
    import arm_emu as ae

    fake = 0x6000_0000
    state = fake + 0x400
    bad = 0
    for kind in range(4):
        for enabled in (True, False):
            # a fresh image per case: a second dispatch on one image sends nothing
            emu = ae.load_firmware(a.code, a.sram)
            ae.run_static_init(emu)
            emu.guard_null_calls()
            emu.uc.mem_map(fake, 0x1000)
            emu.install_dsp_ports()
            emu.write32(fake + OBJECT_FIELD, state)
            emu.write32(state, int(enabled) << 8)
            emu.clear_messages()
            emu.set_reg(0, kind)
            emu.set_reg(4, fake)
            emu.set_reg(13, ae.STACK_TOP - 0x2000)
            emu.uc.emu_start(ARM_DISPATCH, ARM_EXIT, count=200_000)
            sent = {m.dm_word: m.word2 for m in emu.messages}
            chips = sorted({(m.chip, m.core) for m in emu.messages})
            same = sent == words(kind, enabled)
            bad += not same
            text = ", ".join(f"{k:#x} = {v:#x}" for k, v in sorted(sent.items()))
            print(f"type {kind}, vibrato {enabled}: {chips} {text}: {'ok' if same else 'DIFFER'}")
    return 1 if bad else 0


def cmd_golden(_: argparse.Namespace) -> int:
    for kind in range(4):
        print(kind, ", ".join(f"0x{k:08x}" for k in multipliers(kind)))
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    p = sub.add_parser("arm")
    p.add_argument("code", type=Path)
    p.add_argument("sram", type=Path)
    p.set_defaults(run=cmd_arm)
    sub.add_parser("golden").set_defaults(run=cmd_golden)
    a = ap.parse_args(argv)
    return a.run(a)


if __name__ == "__main__":
    sys.exit(main())
