#!/usr/bin/env python3
"""When the firmware restarts the Synth LFO phase: keys against program changes.

Evidence: `docs/research/synth-lfo-law.md` s4. A factory `.ns4p` is recalled by the firmware
(`arm_voice_mode.boot`), then keys and MIDI program changes are sent and the writes to the PNO
core 1 LFO phase words are printed. There are two lanes per layer (`0xB00FE`, `0xB00FF` for A).

    C=target/fw_unpacked
    uv run --with unicorn python tools/arm_lfo_reset.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/12dB Sweep.ns4p"

Needs `unicorn` and the unpacked v1.66 images; nothing vendor-derived is written.
"""

from __future__ import annotations

import argparse
from pathlib import Path

import arm_voice_mode as vm

# VERIFIED (run): the phase accumulator of layer A, lane 0; B and C follow two words apart and the
# second lane one word after its first.
PHASE_WORD = 0xB00FE
EVENTS = (
    ("key on", bytes([0x90, 60, 90])),
    ("key off", bytes([0x80, 60, 0])),
    ("program 1", bytes([0xC0, 1])),
    ("program 1 again", bytes([0xC0, 1])),
    ("program 0", bytes([0xC0, 0])),
)


def phase_word(dm_word: int) -> tuple[str, int] | None:
    """`(layer, lane)` of an LFO phase word, `None` for any other address."""
    offset = dm_word - PHASE_WORD
    if not 0 <= offset < 6:
        return None
    return "ABC"[offset // 2], offset % 2


def lfo_core_writes(messages) -> list[tuple[int, int]]:
    """`(dm_word, value)` of the messages that go to PNO core 1, which owns the LFO."""
    return [(m.dm_word, m.word2) for m in messages if m.chip == "PNO" and m.core == 1]


def format_writes(writes: list[tuple[int, int]]) -> str:
    """`A0=0x40000000 B0=0x40000000`, one token per distinct phase write."""
    out = []
    for dm_word, value in writes:
        found = phase_word(dm_word)
        if found:
            out.append(f"{found[0]}{found[1]}={value:#010x}")
    return " ".join(dict.fromkeys(out)) or "none"


def writes_of(session, rig, data: bytes, ticks: int):  # pragma: no cover - firmware
    """The PNO core 1 writes while `data` settles."""
    import arm_sy_voice as sv

    emu = session.emu
    emu.clear_messages()
    rig.send(data)
    messages = []
    for _ in range(ticks):
        messages += [m for _, m in rig.tick(1)]
        emu.clear_messages()
        sv.pump(emu)
        messages += emu.messages
        emu.clear_messages()
    return lfo_core_writes(messages)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ns = ap.parse_args(argv)

    eeprom, program = ns.eeprom.read_bytes(), ns.program.read_bytes()  # pragma: no cover
    session, rig = vm.boot(ns.image, ns.sram, eeprom, program)  # pragma: no cover
    for name, data in EVENTS:  # pragma: no cover - firmware
        ticks = 200 if data[0] == 0xC0 else 8
        print(f"{name}: {format_writes(writes_of(session, rig, data, ticks))}", flush=True)
    return 0  # pragma: no cover


if __name__ == "__main__":
    raise SystemExit(main())
