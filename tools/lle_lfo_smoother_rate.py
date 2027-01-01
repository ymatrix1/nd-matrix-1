#!/usr/bin/env python3
"""How often the LFO pass smooths its outputs, counted on the full machine.

Renders a program with a synth LFO in the LLE twice, for two lengths, and counts the stores of the
smoothed LFO outputs of ORG core 2 (`DM(0xC1E34..)`). The difference of the two counts over the
difference of the two lengths is the rate. See `docs/research/synth-lfo-smoother-rate.md`.

    cargo build --release -p nord-tools --bin lle_engine_run
    uv run --with numpy python tools/lle_lfo_smoother_rate.py PROGRAM.ns4p --lle-dir DIR --work W

`PROGRAM.ns4p`, `DIR` and `W` hold vendor-derived data: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import lle_full_census as census

#: VERIFIED: the float outputs of LFO k sit at `0xC1E34 + 10 k`, two lanes, followed by their
#: fixed point copies (`docs/research/org-dsp-map.md` section 3). These are the floats of the three
#: layers; `tools/tests/test_lle_lfo_smoother_rate.py` pins the layout.
OUTPUTS = tuple(0xC1E34 + 10 * lfo + lane for lfo in range(3) for lane in range(2))
WINDOW = (OUTPUTS[0], OUTPUTS[-1] - OUTPUTS[0] + 1)
#: ARM timer ticks per second of virtual time (`lle_engine_run`).
TICK_HZ = 24_000
#: VERIFIED: the SY frame rate of the DSPs, in Hz (`docs/research/dsp-frame-rate.md`).
SY_FRAME_HZ = 43_402.34375
TICKS = (3_000, 9_000)
#: Relative error allowed: one pass at either end of the shorter window.
TOLERANCE = 1e-3

STORE = re.compile(r"^\s+pc 0x[0-9a-f]+: (\d+) stores of 0x([0-9a-f]+)\.\.=0x([0-9a-f]+)", re.M)


def stores(report: str) -> dict[int, int]:
    """Stores per output word of an `lle_engine_run --wwatch` report."""
    counts = dict.fromkeys(OUTPUTS, 0)
    for hits, low, high in STORE.findall(report):
        address = int(low, 16)
        if address == int(high, 16) and address in counts:
            counts[address] += int(hits)
    return counts


def rates(short: dict[int, int], long: dict[int, int], ticks=TICKS) -> dict[int, float]:
    """Stores per second of each output between the two run lengths."""
    seconds = (ticks[1] - ticks[0]) / TICK_HZ
    return {address: (long[address] - short[address]) / seconds for address in OUTPUTS}


def every_other_frame(measured: dict[int, float]) -> bool:
    """Every output is stored once per two SY frames."""
    want = SY_FRAME_HZ / 2
    return all(abs(rate / want - 1) < TOLERANCE for rate in measured.values())


def run(ns: argparse.Namespace, ticks: int) -> str:  # pragma: no cover - needs the firmware
    program = str(ns.program.resolve())
    row = {"slug": "lfo", "program": program, "dry_program": program}
    row |= {"engines": ["synth"], "reverb_type": None}
    world = ns.work / "world" / str(ticks)
    census.build_world(world, ns.lle_dir.resolve(), row, "dry")
    args = census.oracle_config(row, "dry", [])
    args[args.index("--ticks") + 1] = str(ticks)
    cmd = [str(ns.exe.resolve()), "--dir", str(world), *args]
    cmd += ["--note-on", f"{census.NOTE_ON}:{census.NOTE}:{census.VELOCITY}"]
    cmd += ["--wwatch", f"org2:{WINDOW[0]:#x}:{WINDOW[1]}"]
    env = census.oracle_env(row, dict(os.environ))
    done = subprocess.run(cmd, capture_output=True, text=True, check=False, env=env)
    if done.returncode != 0:
        raise RuntimeError(done.stderr[-600:])
    return done.stdout


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path, help="a program with a synth LFO")
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    ns.work = ns.work.resolve()
    ns.work.mkdir(parents=True, exist_ok=True)
    measured = rates(*(stores(run(ns, ticks)) for ticks in TICKS))
    for address, rate in measured.items():
        print(f"DM({address:#x}): {rate:9.1f} stores per second")
    ok = every_other_frame(measured)
    print(f"once per two SY frames ({SY_FRAME_HZ / 2:.1f} Hz)" if ok else "NOT once per two frames")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
