#!/usr/bin/env python3
"""What String Res sends to the DSPs: every ARM to DSP message of a strike, on against off.

A sympathetic resonance run by a DSP would have to be switched or fed by the ARM. This holds keys,
strikes one more, releases it and presses the pedal, once with String Res on and once off, and
lists the messages per chip. The level read `0xC00B6BB0` gets a quiet word (as in
`arm_piano_string_res_voices`).

    python tools/arm_piano_string_res_dsp.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"

Reads the local firmware only; prints derived counts (never commit the firmware).
"""

from __future__ import annotations

import argparse
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arm_piano_string_res_voices as voices  # noqa: E402

# Chips that could run a resonance of their own: every DSP but the sample DSP's voices.
SAMPLE_CHIP = "SMP"
# ASSUMED (run): DM ranges the ARM writes one block per voice to (voice records from 0x92400,
# 54 word blocks from 0x93000, 16 word blocks from 0xC0000).
VOICE_ARRAYS = ((0x92400, 0x94000), (0xC0000, 0xC0800))


def split(messages: list[tuple[str, int, int, int]]) -> dict[str, Counter]:
    """`(chip, core, dm word, value)` rows as one multiset per chip."""
    out: dict[str, Counter] = {}
    for chip, core, word, value in messages:
        out.setdefault(chip, Counter())[(core, word, value)] += 1
    return out


def outside_voices(on: Counter, off: Counter) -> list[int]:
    """DM words of the sample DSP that differ and are outside the per voice arrays."""
    changed = (on - off) + (off - on)
    return sorted({word for _, word, _ in changed if not is_voice_word(word)})


def is_voice_word(word: int) -> bool:
    """Whether a sample DSP DM word lies in a per voice array."""
    return any(lo <= word < hi for lo, hi in VOICE_ARRAYS)


def differences(on: dict[str, Counter], off: dict[str, Counter]) -> dict[str, tuple[int, int]]:
    """Per chip whose multisets differ: messages only with String Res on, only with it off."""
    out = {}
    for chip in sorted(set(on) | set(off)):
        a, b = on.get(chip, Counter()), off.get(chip, Counter())
        if a != b:
            out[chip] = (sum((a - b).values()), sum((b - a).values()))
    return out


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--held", type=int, nargs="+", default=[48, 52, 55])
    ap.add_argument("--strike", type=int, default=72)
    ns = ap.parse_args(argv)
    import arm_keydown as kd
    import arm_steady as ast

    rig, counts, restore = voices.prepare(ns, voices.QUIET_WORD)
    emu = rig.emu
    blob = ast.snapshot(emu)
    runs = {}
    for string_res in (1, 0):
        restore(blob, string_res)
        rows: list[tuple[str, int, int, int]] = []

        def step(data: bytes, ticks: int, rows: list = rows) -> None:
            rig.send(data)
            rows += [(m.chip, m.core, m.dm_word, m.word2) for _, m in rig.tick(ticks)]

        for note in ns.held:
            step(kd.note_on(note, 90), 150)
        counts.update(dict.fromkeys(counts, 0))
        step(kd.note_on(ns.strike, 100), 400)
        step(kd.note_off(ns.strike), 200)
        step(bytes([0xB0, 64, 127]), 200)
        step(bytes([0xB0, 64, 0]), 200)
        runs[string_res] = split(rows)
        totals = {chip: sum(c.values()) for chip, c in sorted(runs[string_res].items())}
        print(f"String Res {string_res}: job {counts['jobs']}, messages per chip {totals}")
    diff = differences(runs[1], runs[0])
    print("differences (only on, only off) per chip:", diff)
    others = [chip for chip in diff if chip != SAMPLE_CHIP]
    print("chips other than the sample DSP that differ:", others or "none")
    words = outside_voices(*(runs[s].get(SAMPLE_CHIP, Counter()) for s in (1, 0)))
    print("differing sample DSP words outside the voice arrays:", [hex(w) for w in words] or "none")
    return 0


if __name__ == "__main__":
    sys.exit(main())
