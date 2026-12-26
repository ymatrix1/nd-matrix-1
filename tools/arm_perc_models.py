#!/usr/bin/env python3
"""Which organ models does the percussion edit reach on the booted ARM harness?

For every `Edt_Org_kModel` value (0 B3, 1 Vox, 2 Farfisa, 3 Pipe1, 4 Pipe2, 5 B3 Bass) on organ
layer A, dispatches the percussion edits (off, then on with the 3rd harmonic) and plays three
notes. Prints the PNO words the key writes and which of them differ, and which words of the edit
itself differ. B3 is the positive control.

    uv run --with unicorn --with capstone python tools/arm_perc_models.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap

The addresses are OS v1.66. The snapshot path is a local cache of the booted harness (created when
missing, never committed). Research: `docs/research/organ-percussion-path.md` section 4.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence
from pathlib import Path

import arm_organ_perc as op

MODELS = ("B3", "Vox", "Farfisa", "Pipe1", "Pipe2", "B3 Bass")
OFF = (0, 0, 0, 0)
ON = (1, 1, 0, 0)  # enable, 3rd harmonic, Normal speed and level
NOTES = (48, 60, 72)
SETTLE = 3000  # ticks after the panel edits, so no deferred rewrite falls into the notes
HOLD = 60

Words = list[tuple[str, int, int, int]]  # phase, core, DM word, value


def differing_words(off: Words, on: Words) -> list[int]:
    """DM words whose key writes differ between the two runs, in either direction."""
    return sorted({word for _phase, _core, word, _value in set(off) ^ set(on)})


def render(a: argparse.Namespace, model: int, setting: tuple[int, int, int, int]):  # noqa: ANN201  # pragma: no cover
    """A fresh harness with `model` and `setting`: the edit's PNO words and the notes' writes."""
    import arm_zone_capture as zc

    setup = zc.prepare(a.code, a.sram, a.cache)
    setup.keep({0})
    zc.install_organ_model(setup, model)
    sent = op.apply_perc(setup, setting)
    setup.rig.tick(SETTLE)
    setup.freeze()  # `key_run` restores the frozen state
    notes = {}
    for note in NOTES:
        _rows, on, off = zc.key_run(setup, "organ", 0, note, 100, HOLD, HOLD)
        notes[note] = [
            (phase, m.core, m.dm_word, m.word2)
            for phase, messages in (("on", on), ("off", off))
            for _tick, m in messages
            if m.chip == "PNO"
        ]
    return [(m.dm_word, m.word2) for m in sent if m.chip == "PNO"], notes


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("code", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("cache", type=Path)
    p.add_argument("--models", type=int, nargs="*", default=list(range(len(MODELS))))
    return p.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    a = parse_args(argv)
    for model in a.models:
        edit_off, off = render(a, model, OFF)
        edit_on, on = render(a, model, ON)
        edit = {f"{w:#x}": f"{v:#010x}" for w, v, _old in op.diff_words(edit_off, edit_on)}
        keys = {n: len(differing_words(off[n], on[n])) for n in NOTES}
        print(
            f"{MODELS[model]}: key writes off {[len(off[n]) for n in NOTES]} "
            f"on {[len(on[n]) for n in NOTES]}; words that differ per note {keys}; "
            f"edit words that differ {edit or 'none'}",
            flush=True,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
