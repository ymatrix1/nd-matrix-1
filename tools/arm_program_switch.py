#!/usr/bin/env python3
"""Does a program change touch a sounding voice? Asked of the booted ARM.

Presses a key, sends a MIDI Program Change while it is held, releases it, and compares the voice
words (`0xC1DC0..0xC1DFF` of the DSPs) written at the key with those the program change writes.
See `docs/research/program-change-voices.md`.

    uv run --with unicorn python tools/arm_program_switch.py CODE SRAM \
        --eeprom target/oled/eeprom.bin --program PROGRAM.ns4p

v1.66 addresses (`arm_layout.bind` translates them on another OS version). Only numbers are
printed; the image and the program stay local (D20, D128).
"""

from __future__ import annotations

import argparse
from pathlib import Path

VOICE_WORDS = range(0xC1DC0, 0xC1E00)  # VERIFIED (run): the voice status words of each DSP
KEY = 60

Message = tuple[str, int, int, int]  # chip, core, DM word, value


def voice_words(messages: list[Message]) -> dict[tuple[str, int, int], int]:
    """`(chip, core, word) -> value` of the voice words written, the last write winning."""
    return {(chip, core, word): v for chip, core, word, v in messages if word in VOICE_WORDS}


def summary(on: list[Message], change: list[Message], off: list[Message]) -> dict[str, list]:
    """The voice words the key wrote, those of them the program change wrote again, and those the
    release wrote."""
    held = voice_words(on)
    return {
        "held": sorted(held),
        "touched_by_change": sorted(set(held) & set(voice_words(change))),
        "released": sorted(set(held) & set(voice_words(off))),
    }


def run(ns) -> dict[str, list]:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    import arm_sy_voice as sv
    import arm_voice_mode as vm

    session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), ns.program.read_bytes())
    emu = session.emu

    def send(data: bytes, ticks: int) -> list[Message]:
        emu.clear_messages()
        rig.send(data)
        seen = []
        for _ in range(ticks):
            seen += [m for _, m in rig.tick(1)]
            emu.clear_messages()
            sv.pump(emu)
            seen += emu.messages
            emu.clear_messages()
        return [(m.chip, m.core, m.dm_word, m.word2) for m in seen]

    on = send(bytes([0x90, KEY, 90]), 60)
    change = send(bytes([0xC0, ns.to]), 300)
    off = send(bytes([0x80, KEY, 0]), 60)
    return summary(on, change, off)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--to", type=int, default=1, help="program number of the change")
    for name, words in run(ap.parse_args(argv)).items():
        print(name, [f"{chip}{core}:{word:#x}" for chip, core, word in words])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
