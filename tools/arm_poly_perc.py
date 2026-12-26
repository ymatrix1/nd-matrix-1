#!/usr/bin/env python3
"""Does the Poly percussion edit (`Edt_OrgCom_kPolyPercEnable_revB`, `0xE1`) change B3 key events?

On the booted ARM harness with organ model 0 and percussion on the 2nd harmonic, dispatches `0xE1`
with value 0 and then 1 to every organ layer, through the same dispatcher a panel edit uses, then
plays a fixed key script. Prints what the dispatch sends, what each value cell holds afterwards and
whether any key event writes different PNO words. The periodic tonewheel leakage `0xC00BD9E0` is
patched to return at once: it is not part of the key routines.

    uv run --with unicorn --with capstone python tools/arm_poly_perc.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap

The addresses are OS v1.66. The snapshot path is a local cache of the booted harness (created when
missing, never committed). Research: `docs/research/organ-percussion-consumer.md`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from collections.abc import Sequence
from itertools import zip_longest
from pathlib import Path

import arm_bass_alloc_oracle as bo

EDIT_ID = 0xE1
# The words `docs/research/arm-organ-messages.md` records for this edit.
EDIT_BLOCK = range(0x95241, 0x953D0)
# (down, MIDI key): overlapping holds, a release under another key, a new key after all are up.
SCRIPT = (
    (True, 48),
    (True, 60),
    (True, 64),
    (False, 48),
    (True, 67),
    (False, 60),
    (False, 64),
    (False, 67),
    (True, 72),
    (False, 72),
)
SETTLE = 3000  # ticks after a panel edit: its deferred rewrite must not fall into the script
EVENT_TICKS = 60

Writes = list[tuple[int, int]]


def block_summary(writes: Sequence[tuple[int, int]]) -> tuple[int, int]:
    """How many writes fall in `EDIT_BLOCK` and how many of those are not zero."""
    block = [value for word, value in writes if word in EDIT_BLOCK]
    return len(block), sum(value != 0 for value in block)


def differing_events(a: Sequence[Writes], b: Sequence[Writes]) -> list[int]:
    """Indices of the key events whose writes differ; a missing event differs."""
    return [i for i, (x, y) in enumerate(zip_longest(a, b)) if x != y]


def set_up_percussion(aec, emu, store: int, ids: dict[str, int]) -> None:  # noqa: ANN001
    """Percussion on, 2nd harmonic. A failed edit raises: the key events of a run without
    percussion would match and read as a result."""
    for name, setting in (("enable", 1), ("harmonic", 0)):
        aec.checked_messages(
            aec.apply_value(emu, store, ids[name], setting, window=400_000),
            f"percussion {name} = {setting}",
        )


def play(harness, value: int) -> tuple[Writes, list[int], list[Writes]]:  # noqa: ANN001  # pragma: no cover
    """Restores the harness, dispatches `value` and plays the script: the dispatch's PNO writes,
    the value cells and the PNO writes of every key event."""
    import arm_edit_capture as aec
    import arm_keydown as kd
    from arm_organ_perc import PERC_IDS

    emu = harness.emu
    harness.restore()
    harness.set_drawbars(0, "888888888")
    found = aec.first_store_per_layer(aec.find_stores(emu))
    stores = [s.address for s in found if s.kind == "organ"]
    set_up_percussion(aec, emu, stores[0], PERC_IDS)
    sent: Writes = []
    for store in stores:
        during, later, error = aec.apply_value(emu, store, EDIT_ID, value, window=400_000)
        if error:
            raise RuntimeError(f"edit 0xE1 = {value}: {error}")
        sent += [(m.dm_word, m.word2) for m in during + later if m.chip == "PNO"]
    cells = [emu.read32(aec.value_cell(emu, store, EDIT_ID)) for store in stores]
    setup = harness.setup
    setup.freeze()
    setup.reset()
    setup.rig.tick(SETTLE)
    emu.uc.mem_write(bo.LEAKAGE, struct.pack("<I", bo.BX_LR))
    emu.uc.ctl_remove_cache(bo.LEAKAGE, bo.LEAKAGE + 0x250)
    events = []
    for down, key in SCRIPT:
        setup.rig.send(kd.note_on(key, 100) if down else kd.note_off(key, velocity=64))
        out: Writes = []
        for _ in range(EVENT_TICKS):
            out += [
                (m.dm_word, m.word2)
                for _t, m in setup.rig.tick(1)
                if m.chip == "PNO" and m.dm_word not in bo.IDLE_WORDS
            ]
        events.append(out)
    return sent, cells, events


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("code", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("cache", type=Path)
    return p.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    import arm_bass_real_path as rp

    a = parse_args(argv)
    harness = rp.Harness(a.code, a.sram, a.cache, 0, 60)
    runs = {}
    for value in (0, 1):
        sent, cells, events = play(harness, value)
        count, nonzero = block_summary(sent)
        print(
            f"0xE1 = {value}: cells {cells}; the dispatch sends {len(sent)} PNO writes, "
            f"{count} in 0x95241..0x953CF, {nonzero} of those not zero; "
            f"writes per key event {[len(e) for e in events]}"
        )
        runs[value] = events
    differ = differing_events(runs[0], runs[1])
    print(f"key events that differ between the values: {differ or 'none'} of {len(SCRIPT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
