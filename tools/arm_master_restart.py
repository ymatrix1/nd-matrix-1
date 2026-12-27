#!/usr/bin/env python3
"""What a `Hard` Master Clock keyboard sync restarts on the booted ARM.

Three checks on a patched program (Synth A arpeggiator, Master Clock on):

- `listeners`: the objects registered on the master position object (`[root] + 0xE8` / `+0xEC`);
- `messages`: the DSP messages of a first key with keyboard sync Off against Hard;
- `timing`: when the arpeggiator plays after that key, sync Hard against Off.

The harness has no position word, so `timing` restarts the fed position when the firmware calls
its restart (`0xC023C690`). See `docs/research/master-clock-fw.md`.

    uv run --with unicorn --with capstone --with pillow python tools/arm_master_restart.py \
        CODE SRAM --eeprom target/oled/eeprom.bin --program PROGRAM.ns4p

v1.66 addresses (`arm_layout.bind` translates them on another OS version). Only numbers are
printed; the image and the program stay local (D20, D128).
"""

from __future__ import annotations

import argparse
from pathlib import Path

RESTART = 0xC023C690  # VERIFIED (listing): the position restart of a master phase object
PATTERN_PLAYER = 0xC023C984  # VERIFIED (run): first method of an arpeggiator pattern player
OFF, HARD = 0, 2
PATCHES = ["A.run=1", "A.mode=0", "A.mst_clk=1", "A.kb_sync=0", "A.rate=100", "A.direction=0"]


def first_note_ms(events: list[tuple[int, str]], key_at: int) -> float | None:
    """Milliseconds from the key to the first note-on at or after it (24 ticks a millisecond)."""
    return next(
        ((t - key_at) / 24 for t, kind in events if kind == "note_on" and t >= key_at), None
    )


def run(ns) -> None:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    import arm_arp_events as ev
    import arm_arp_select as sel
    import arm_dsp_capture as dc
    import arm_keydown as kd
    import arm_master_clock as mc
    import arm_steady as ast
    import arm_sy_voice as sv

    ns.tempo = 120.0
    captures = {}
    for mode in (OFF, HARD):
        emu, rig, rec, _rows = sel.boot(ns, PATCHES)
        emu.write32(mc.find_object(emu, mc.SYNC_VPTR) + mc.MODE, mode)
        if mode == OFF:
            root = emu.read32(ev.MASTER_ROOT)
            for offset in ev.MASTER_OFFSETS:
                obj = emu.read32(root + offset)
                items = [emu.read32(obj + 4 + 4 * i) for i in range(emu.read32(obj))]
                methods = [emu.read32(emu.read32(i)) for i in items]
                players = sum(m == PATTERN_PLAYER for m in methods)
                print(f"listeners +{offset:#x}: {len(items)}, pattern players {players}")
        dc.run_phase(rig, 500, "idle")

        def press(rig=rig) -> None:
            rig.send(kd.note_on(60, 100))

        captures[mode] = dc.run_phase(rig, 60, "key", action=press)
        rig.send(kd.note_off(60))

        events: list[tuple[int, str]] = []

        def on_restart(_uc, _a, _s, _u, rec=rec) -> None:  # noqa: ANN001
            rec.t_ref = rec.now()

        def on_note(_uc, _a, _s, _u, rec=rec, events=events) -> None:  # noqa: ANN001
            events.append((rec.now(), "note_on"))

        for pc, fn in ((RESTART, on_restart), (ev.NOTE_ON, on_note)):
            emu.uc.hook_add(emu._u.UC_HOOK_CODE, fn, begin=pc, end=pc)

        def ticks(n: int, emu=emu) -> None:
            for _ in range(n):
                ast.run_ticking(emu, ev.INSNS_PER_TICK, per_tick=ev.INSNS_PER_TICK)
                sv.pump(emu)

        rec.restart_masters()
        ticks(24 * 500)
        for wait in (37, 90):
            ticks(24 * wait)
            key_at = rec.now()
            rig.send(kd.note_on(60, 100))
            ticks(24 * 300)
            print(f"timing mode {mode}: first note {first_note_ms(events, key_at):.2f} ms")
            rig.send(kd.note_off(60))
            ticks(24 * 400)
    diff = sel.differing(captures[OFF], captures[HARD])
    print(f"messages: {len(diff)} kinds differ")
    for row, count in diff:
        print(f"  {count} {row}")


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    run(ap.parse_args(argv))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
