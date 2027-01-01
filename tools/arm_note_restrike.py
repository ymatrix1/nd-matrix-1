#!/usr/bin/env python3
"""A second Note On for a key that is still held (a lost Note Off, issue #2128), on the ARM.

Evidence: `docs/research/repeated-note-on.md`. Keys go to the MIDI UART as in `arm_keydown.py`.
`piano` boots the default program and counts the functions each event enters (no piano library is
loaded, so the piano layer sends no DSP words). `words` boots a `.ns4p` from a blank EEPROM image
(`make_program_eeprom.py`) and prints the synth key status words and the number of other DSP
messages per event, with the key functions entered.

    C=target/fw_unpacked
    uv run --with unicorn python tools/arm_note_restrike.py piano \
        $C/bank0_CODE.bin $C/bank0_SRAM.bin
    uv run --with unicorn python tools/arm_note_restrike.py words $C/bank0_CODE.bin \
        $C/bank0_SRAM.bin --program "target/programs/Smooth Lead.ns4p"

Needs `unicorn` and the unpacked v1.66 images; nothing vendor-derived is written.
"""

from __future__ import annotations

import argparse
from pathlib import Path

import arm_keydown as kd
import arm_voice_mode as vm
import make_program_eeprom as mp

_ON = ("on", 60, 90)
_HARD = ("on", 60, 120)
_OFF = ("off", 60)

SEQUENCES = {
    "single": [_ON, _OFF],
    # The second Note On, then one Note Off, then a normal press and release.
    "repeated": [_ON, _HARD, _OFF, _ON, _OFF],
    "repeated-two-offs": [_ON, _ON, _OFF, _OFF],
    "repeated-sustain": [("sus", 127), _ON, _ON, _OFF, ("sus", 0)],
}
# Ticks (1 ms) run after each event.
TICKS = 100


def format_event(event: tuple, words: list[str], others: int) -> str:
    """`on60@90 [PNO2.v0:0b/60/5a] other=0`."""
    head = f"{event[0]}{event[1]}" + (f"@{event[2]}" if len(event) > 2 else "")
    return f"{head} [{' '.join(words)}] other={others}"


def piano(code: Path, sram: Path, cache: Path | None) -> None:  # pragma: no cover - firmware
    rig = kd.build_rig(code, sram, cache)
    counts = kd.count_calls(rig.emu)
    rig.tick(2)
    for event in SEQUENCES["repeated"]:
        for name in counts:
            counts[name] = 0
        rig.send(vm.midi(event))
        rig.tick(TICKS)
        entered = {n: c for n, c in counts.items() if c and n != "midi_parser"}
        print(event, entered, flush=True)


def words(code: Path, sram: Path, program: bytes) -> None:  # pragma: no cover - firmware
    import arm_sy_voice as sv

    eeprom = mp.make_image(mp.blank_base(), program, "restrike")
    session, rig = vm.boot(code, sram, eeprom, program)
    counts = kd.count_calls(session.emu)
    for name, sequence in SEQUENCES.items():
        session.reset()
        print(f"== {name}")
        for event in sequence:
            session.emu.clear_messages()
            for function in counts:
                counts[function] = 0
            rig.send(vm.midi(event))
            messages = []
            for _ in range(TICKS):
                messages += [m for _, m in rig.tick(1)]
                session.emu.clear_messages()
                sv.pump(session.emu)
                messages += session.emu.messages
                session.emu.clear_messages()
            keys, others = [], 0
            for m in messages:
                word = vm.decode_key_word(m.dm_word, m.word2)
                if word:
                    keys.append(f"{m.chip}{m.core}.{word.text()}")
                else:
                    others += 1
            entered = {n: c for n, c in counts.items() if c and n != "midi_parser"}
            print(format_event(event, list(dict.fromkeys(keys)), others), entered, flush=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("command", choices=("piano", "words"))
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path, help="`piano`: settled snapshot to reuse")
    ap.add_argument("--program", type=Path, help="`words`: the `.ns4p` to boot")
    ns = ap.parse_args(argv)
    if ns.command == "words" and ns.program is None:
        ap.error("words needs --program")
    if ns.command == "piano":  # pragma: no cover - firmware
        piano(ns.image, ns.sram, ns.cache)
    else:  # pragma: no cover - firmware
        words(ns.image, ns.sram, ns.program.read_bytes())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
