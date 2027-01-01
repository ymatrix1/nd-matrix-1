#!/usr/bin/env python3
"""Where the firmware applies the synth layer pan, read from the LLE
(`docs/research/synth-layer-pan.md` s5).

Every effect of a synth layer runs on the FX chips. The tool holds enough notes to use all three
synth voice cores and samples the voice words each of them puts into FX core 1's receive block,
with every layer pan centred and then hard right. If the pan is applied ahead of the effects, the
left words are already silent when they reach the FX chip. It also lists the instructions of the
voice cores that load the gain words.

    cargo build --release -p nord-tools --bin lle_engine_run
    uv run --with numpy python tools/synth_layer_pan_place.py PROGRAM.ns4p --lle-dir DIR --work W

`PROGRAM.ns4p`, `DIR` and `W` hold vendor-derived data: keep them out of the repository.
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
from synth_layer_pan_probe import write_pan

#: VERIFIED: FX core 1 receive blocks of the three synth voice cores, the plan `lle_engine_run`
#: parses from the images' descriptors (`docs/research/lle-fx-routing.md` s1).
BLOCKS = {"org1": 0xC01BC, "org2": 0xC01E4, "pno2": 0xC020C}
#: EMPIRICAL (this tool): words of a block that carry voice audio, left at even offsets and right
#: at odd ones.
VOICE_WORDS = 16
#: Layer A left and right gain words of each voice core (`docs/research/synth-knob-laws.md`).
PAN_WORDS = 0xC1390
#: Peak under which a word counts as silent (the runner prints six decimals).
SILENT = 1e-6
#: Held notes: more than one core's voices, so all three cores sound.
NOTES = tuple(range(36, 80))
TICKS = 6_000

PROBE = re.compile(r"^probe fx1:0x([0-9a-f]+)\+1: peak ([0-9.]+)", re.M)
SITE = re.compile(r"^rwatch (\w+):0x[0-9a-f]+\+\d+: (\d+) load sites", re.M)


def parse_probes(text: str) -> dict[int, float]:
    """Peak per probed FX core 1 address of an `lle_engine_run` report."""
    return {int(addr, 16): float(peak) for addr, peak in PROBE.findall(text)}


def parse_readers(text: str) -> dict[str, int]:
    """Load sites of the gain words per watched core."""
    return {node: int(sites) for node, sites in SITE.findall(text)}


def sides(peaks: dict[int, float], base: int) -> tuple[float, float]:
    """Largest left and right peak of the voice words of the block at `base`."""
    left = max(peaks[base + i] for i in range(0, VOICE_WORDS, 2))
    right = max(peaks[base + i] for i in range(1, VOICE_WORDS, 2))
    return left, right


def panned_at_entry(centre: dict[int, float], hard_right: dict[int, float]) -> dict[str, bool]:
    """Per voice core: both sides sound centred and only the right side sounds hard right."""
    out = {}
    for node, base in BLOCKS.items():
        cl, cr = sides(centre, base)
        rl, rr = sides(hard_right, base)
        out[node] = cl >= SILENT and cr >= SILENT and rl < SILENT and rr >= SILENT
    return out


def command_tail() -> list[str]:
    """Probes, watches and the held chord."""
    tail = []
    for base in BLOCKS.values():
        for i in range(VOICE_WORDS):
            tail += ["--probe", f"fx1:{base + i:#x}:1"]
    for node in BLOCKS:
        tail += ["--rwatch", f"{node}:{PAN_WORDS:#x}:2"]
    for note in NOTES:
        tail += ["--note-on", f"{census.NOTE_ON}:{note}:{census.VELOCITY}"]
    return tail


def run(ns: argparse.Namespace, raw: int) -> str:  # pragma: no cover - needs the firmware
    program = ns.work / f"place{raw}.ns4p"
    data = ns.program.read_bytes()
    for layer in range(3):
        data = write_pan(data, raw, layer)
    program.write_bytes(data)
    row = {"slug": f"place{raw}", "program": str(program), "dry_program": str(program)}
    row |= {"engines": ["synth"], "reverb_type": None}
    world = ns.work / "world" / f"place{raw}"
    census.build_world(world, ns.lle_dir.resolve(), row, "dry")
    args = census.oracle_config(row, "dry", [])
    cmd = [str(ns.exe.resolve()), "--dir", str(world), *args, *command_tail()]
    cmd[cmd.index("--ticks") + 1] = str(TICKS)
    env = census.oracle_env(row, dict(os.environ))
    done = subprocess.run(cmd, capture_output=True, text=True, check=False, env=env)
    if done.returncode != 0:
        raise RuntimeError(done.stderr[-600:])
    return done.stdout


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path, help="a program with synth layers only")
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    ns.work = ns.work.resolve()
    ns.work.mkdir(parents=True, exist_ok=True)
    reports = {raw: run(ns, raw) for raw in (0, 60)}
    peaks = {raw: parse_probes(text) for raw, text in reports.items()}
    for node, base in BLOCKS.items():
        for raw in (0, 60):
            left, right = sides(peaks[raw], base)
            print(f"{node} pan raw {raw:2d}: left peak {left:.6f}  right peak {right:.6f}")
    print("gain word load sites:", parse_readers(reports[60]))
    verdict = panned_at_entry(peaks[0], peaks[60])
    print("panned before the FX chip:", verdict)
    return 0 if all(verdict.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
