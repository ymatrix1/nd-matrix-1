#!/usr/bin/env python3
"""Does a program load restart the arpeggiator's position? Asked of the booted ARM.

Boots a program with Synth A patched to an Up arpeggio from the Master Clock, holds a key,
sends a MIDI Program Change and counts the calls of the position restart and the DSP messages
of the load. The control run sets keyboard sync to `Hard`, whose first key must call the
restart, so that a count of 0 at the change means something. See
`docs/research/sequencer-first-position.md`.

    uv run --with unicorn --with capstone --with pillow python tools/arm_arp_program_change.py \
        CODE SRAM --eeprom target/oled/eeprom.bin --program PROGRAM.ns4p

v1.66 addresses (`arm_layout.bind` translates them on another OS version). Only numbers are
printed; the image and the program stay local (D20, D128).
"""

from __future__ import annotations

import argparse
from pathlib import Path

from arm_master_restart import HARD, OFF, PATCHES, RESTART

# VERIFIED (run, `tools/arm_master_restart.py`): a `Hard` restart writes these words of the PNO chip
# (the FX chip has its own word at `0xB0162`, which every program load writes).
POSITION_WORDS = (0xB0162, 0xB0166, 0xB0167)


def verdict(control_key: int, change: int, load_messages: int) -> str:
    """What the three counts say; `unknown` when the control or the load did not happen."""
    if control_key == 0 or load_messages == 0:
        return "unknown"
    return "restarts" if change else "keeps the position"


def run(ns) -> str:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    import arm_arp_events as ev
    import arm_arp_select as sel
    import arm_master_clock as mc
    import arm_steady as ast
    import arm_sy_voice as sv

    ns.tempo = 120.0
    counts = {}
    for mode in (OFF, HARD):
        emu, rig, rec, _rows = sel.boot(ns, PATCHES)
        emu.write32(mc.find_object(emu, mc.SYNC_VPTR) + mc.MODE, mode)
        calls = [0]

        def on_restart(_uc, _a, _s, _u, calls=calls) -> None:  # noqa: ANN001
            calls[0] += 1

        emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_restart, begin=RESTART, end=RESTART)

        def send(data: bytes, ms: int, emu=emu, rig=rig) -> tuple[int, int]:
            emu.clear_messages()
            rig.send(data)
            seen = position = 0
            for _ in range(24 * ms):
                ast.run_ticking(emu, ev.INSNS_PER_TICK, per_tick=ev.INSNS_PER_TICK)
                sv.pump(emu)
                seen += len(emu.messages)
                position += sum(
                    m.chip == "PNO" and m.dm_word in POSITION_WORDS for m in emu.messages
                )
                emu.clear_messages()
            return seen, position

        rec.restart_masters()
        send(bytes([0x90, 60, 100]), 500)
        at_key, calls[0] = calls[0], 0
        messages, position = send(bytes([0xC0, ns.to]), 1000)
        counts[mode] = (at_key, calls[0], messages)
        name = "Hard" if mode == HARD else "Off"
        print(
            f"sync {name}: restarts at key {at_key}, at change {calls[0]}, messages {messages}, "
            f"position words {position}"
        )
    result = verdict(counts[HARD][0], counts[OFF][1], counts[OFF][2])
    print(f"program change: {result}")
    return result


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--to", type=int, default=1, help="program number of the change")
    run(ap.parse_args(argv))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
