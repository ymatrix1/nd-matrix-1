#!/usr/bin/env python3
"""Which taps the synth and organ delay routines send back (`fw_delay_loop`, OQ97).

Calls `0x1208AF` (FX core 1 image, two blocks a call) or `0x1208D9` (PNO image, core 1, one block)
in `sharc-fx` on the synthetic context of `fx_delay_level`, with the two straight feedback words at
1, silent input and a ring that is filled for the first call only. The only signal is then the taps
of that call, and the block in which they reach the send buffer gives the lag.

    cargo build --release -p nord-sharc --bin sharc-fx
    python tools/fx_delay_loop_lag.py organ pno_core1_sram.bin
    python tools/fx_delay_loop_lag.py synth fx_core1_sram.bin

Findings: `docs/research/fx-delay-loop-units.md`. Only derived numbers are printed (D20, D128).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_delay_level as level  # noqa: E402
from fx_pe import fpack  # noqa: E402

CALLS = 3
#: stereo frames times two channels of one block
BLOCK = 4
#: the straight feedback words `ll` and `rr`, target and smoother state
FEEDBACK = (-0x1A, -0x12, -0x19, -0x11)
#: ring words the two taps of each unit can reach
RING = {"organ": (level.ORGAN_LINE - 128, level.ORGAN_LINE + 2), "synth": (0xC0100, 0xC0300)}


def lag_blocks(outputs: list[list[float]], sends: list[list[float]]) -> int | None:
    """Blocks between the first block of `outputs` that sounds and the first block of `sends` that
    carries it. `None` when either stays silent or the sends do not repeat that block."""
    out = [call[i : i + BLOCK] for call in outputs for i in range(0, len(call), BLOCK)]
    back = [call[i : i + BLOCK] for call in sends for i in range(0, len(call), BLOCK)]
    first = next((i for i, b in enumerate(out) if any(b)), None)
    heard = next((i for i, b in enumerate(back) if any(b)), None)
    if first is None or heard is None:
        return None
    same = all(abs(a - b) <= 1e-6 for a, b in zip(out[first], back[heard]))
    return heard - first if same else None


def probe_pokes(name: str) -> list[str]:
    """`sharc-fx` arguments that set the feedback, the taps and the ring."""
    words: dict[int, int] = {level.CTX + o: level.bits(1.0) for o in FEEDBACK}
    if name == "organ":
        for o, v in {0x15: 20.0, 0x16: 20.0, 0x17: 0.0, 0x18: 0.0, 0x19: 0.0}.items():
            words[level.CTX + o] = level.bits(v)
        words[level.CTX + 0x1A] = level.ORGAN_LINE
        words[level.CTX + 0x21] = level.ORGAN_LEN * 16
    args = []
    for address, word in words.items():
        args += ["--poke", f"{address:#x}={word:#x}"]
    packed = fpack(level.bits(0.25))
    for address in range(*RING[name]):
        word = packed | packed << 16 if name == "synth" else packed
        args += ["--poke", f"0:{address:#x}={word:#x}"]
        for call in range(1, CALLS):
            args += ["--poke", f"{call}:{address:#x}=0x0"]
    return args


def probe_args(name: str) -> list[str]:
    """All `sharc-fx` arguments after the image."""
    size = BLOCK * level.UNITS[name].blocks
    args = level.oracle_args(name, [[0.0] * size for _ in range(CALLS)])
    args += probe_pokes(name)
    return args + ["--dump", f"{level.SENDS:#x}:{size}", "--dump", f"{level.FRAMES:#x}:{size}"]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the image and oracle
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("unit", choices=level.UNITS)
    ap.add_argument("image", type=Path)
    ap.add_argument("--sharc-fx", type=Path, default=Path("target/release/sharc-fx"))
    ns = ap.parse_args(argv)
    # a response file: the ring pokes alone pass the Windows command line limit
    calls = level.run_oracle(ns.sharc_fx, ns.image, probe_args(ns.unit))
    size = BLOCK * level.UNITS[ns.unit].blocks
    read = lambda base: [[level.value(c[base + i]) for i in range(size)] for c in calls]  # noqa: E731
    lag = lag_blocks(read(level.FRAMES), read(level.SENDS))
    print(f"{ns.unit}: the sends carry the taps of {lag} block(s) before")
    return 0 if lag == 1 else 1


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
