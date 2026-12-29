#!/usr/bin/env python3
"""What `kDlyFbFxType` changes in the words of the delay itself, checked on the booted ARM.

Drives the delay unit with every feedback effect type and compares what the ARM writes with the
closed forms of `crates/nord-core/src/fx/fw_delay_fb_type.rs`:

* the two `kDlyFbkFilt` all-pass words, for all four filter values: every `kDlyFbkAmt` value for the
  types with their own corners on a synth unit, five values otherwise and on the piano and organ
  units (worst absolute error);
* the straight and ping-pong send matrix words, where `FLAM` alone differs: the left line's feedback
  `c[-0x1A]` is `fb^(1 + D / T)`, at three delay times.

    uv run --with unicorn python -I tools/fx_delay_fb_type_words.py \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap

Only residuals are printed (D20). Takes about 20 minutes.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from fx_delay_fb_words import CORNERS, SYNTH_RATE, pole, value
from fx_delay_rig import delay_edits

#: `kDlyFbFxType` -> limits on the corners, `((hp at fb 0, at 127), (lp at fb 0, at 127))`, at the
#: unit rate (twice the table of the Rust port). Types not named write the plain delay's words.
LIMITS = {
    2: ((30.0, 30.0), (7500.0, 7500.0)),  # ENS
    3: ((30.0, 30.0), (7500.0, 7500.0)),
    6: ((30.0, 30.0), (5000.0, 5000.0)),  # CHOR
    7: ((30.0, 125.0), (5000.0, 5000.0)),
    11: ((0.0, 0.0), (8000.0, 10000.0)),  # SPACE variation
}
NO_LIMIT = ((0.0, 0.0), (math.inf, math.inf))
#: `FLAM` offset in frames at 43,402.34 Hz, by `kDlyFbFxType`.
FLAM_FRAMES = {8: 1797.0, 9: 3594.0}
#: Frames per millisecond of the delay time word `c[0x15]`.
FRAMES_PER_MS = 43.402_339
#: `kDlyRateClkDiv` value (`None`: the boot time) -> delay time in ms.
TIMES = {None: 250.0, 0: 1500.0, 16383: 20.0}
#: delay routine of the synth, piano and organ units
ROUTINES = (0x1208AF, 0x1206B0, 0x1208D9)
UNITS = {0: SYNTH_RATE, 3: SYNTH_RATE / 2, 4: SYNTH_RATE / 2}
SOME_FB = (0, 1, 64, 96, 127)
#: One `f32` step at 1.0. Absolute, because the `SPACE` variation's low-pass pole passes near zero
#: on the piano and organ units, where the same error is 18 ulp (3 on the synth units).
MAX_ABS = 1.2e-7
#: relative error allowed on the `FLAM` feedback word (the ARM's `pow` is single precision)
MAX_REL = 2e-3


def poles(delay_type: int, mode: int, fb: int, rate: float) -> tuple[float, float]:
    """`(a1, a2)` for `kDlyFbFxType`, `kDlyFbkFilt = mode`, `kDlyFbkAmt = fb`."""
    hp, lp = CORNERS[mode]
    low, high = LIMITS.get(delay_type, NO_LIMIT)
    hp = (max(hp[0], low[0]), max(hp[1], low[1]))
    lp = (min(lp[0], high[0]), min(lp[1], high[1]))
    x = fb / 127.0

    def lerp(f: tuple[float, float]) -> float:
        a, b = pole(f[0], rate), pole(f[1], rate)
        return a + (b - a) * x

    return lerp(hp), -lerp(lp)


def left_feedback(delay_type: int, fb: int, time_ms: float) -> float:
    """`c[-0x1A]`: the left line's feedback of a straight delay."""
    frames = FLAM_FRAMES.get(delay_type, 0.0)
    return (fb / 127.0) ** (1.0 + frames / FRAMES_PER_MS / time_ms)


def delay_state(words: dict[int, int]) -> int:
    """State pointer of the delay record among the written `{DM word: value}`."""
    for address, routine in sorted(words.items()):
        if routine in ROUTINES and address + 2 in words:
            return words[address + 2]
    raise ValueError("no delay record")


def sweep(unit: int, delay_type: int) -> tuple[int, ...]:
    """The `kDlyFbkAmt` values checked for this unit and type."""
    return tuple(range(128)) if unit == 0 and delay_type in LIMITS else SOME_FB


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--params", type=Path, default=Path("docs/research/arm-edit-params.csv"))
    ns = ap.parse_args(argv)
    import arm_edit_capture as cap
    import fx_enable

    rig = fx_enable.Rig(ns.code, ns.sram, ns.cache, ns.params)

    def q16(edits, name: str, v: int) -> None:
        p = rig.params["Edt_Effects_" + name]
        result = cap.apply_value(rig.emu, edits.address, p.edit_id, v << 16, 2_000_000)
        for m in cap.checked_messages(result, name):
            if (m.chip, m.core, m.path, m.dm_word) not in rig.noise:
                edits.words[m.dm_word] = m.word2

    failed = 0
    for unit, rate in UNITS.items():
        for delay_type in range(12):
            edits = delay_edits(rig, unit, delay_type)
            state = delay_state(edits.words)
            values, worst = sweep(unit, delay_type), 0.0
            for mode in range(4):
                q16(edits, "kDlyFbkFilt", mode)
                for fb in values:
                    edits.set("kDlyFbkAmt", fb)
                    got = [value(edits.words[state - o]) for o in (0xB, 0xA)]
                    want = poles(delay_type, mode, fb, rate)
                    worst = max(worst, *(abs(g - w) for g, w in zip(got, want)))
            failed += worst > MAX_ABS
            print(
                f"unit {unit} type {delay_type}: all-pass words, {4 * len(values)} settings, "
                f"worst absolute error {worst:.1e}",
                flush=True,
            )
        for delay_type in (0, 8, 9):
            for clk_div, time_ms in TIMES.items():
                edits = delay_edits(rig, unit, delay_type)
                if clk_div is not None:
                    edits.set("kDlyRateClkDiv", clk_div)
                worst = 0.0
                for fb in (1, 32, 64, 96, 127):
                    edits.set("kDlyFbkAmt", fb)
                    state = delay_state(edits.words)
                    left, right = (value(edits.words[state - o]) for o in (0x1A, 0x19))
                    want = left_feedback(delay_type, fb, time_ms)
                    worst = max(worst, abs(left / want - 1.0), abs(right / (fb / 127.0) - 1.0))
                failed += worst > MAX_REL
                print(
                    f"unit {unit} type {delay_type} time {time_ms:g} ms: feedback words, "
                    f"worst relative error {worst:.1e}",
                    flush=True,
                )
    print("FAIL" if failed else "all words as documented")
    return 1 if failed else 0


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
