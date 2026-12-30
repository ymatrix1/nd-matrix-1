#!/usr/bin/env python3
"""Reads the LFO offset and depth words of every synth LFO destination and wave from the LLE.

The DSP writes `DM(0xC1E37) = smooth(wave + DM(0xC13A9)) / 4`, so an offset of 1 gives a word that
only goes one way and an offset of 0 a word centred on zero. One run per (destination, wave): a
factory program with one synth layer is edited, put in the EEPROM and played, and the words are
probed. Only numbers are written (D20, D128). Result: `docs/research/synth-lfo-pitch-range.md`.

    python tools/lle_lfo_dest.py --lle-dir DIR --ns4 target/release/ns4 \
        --engine target/release/lle_engine_run --program "Program/Bank A/Dual Gates.ns4p" \
        --work W --out docs/research/data/synth-lfo-dest-words.csv
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import synth_voice_stage as vs

DESTINATIONS = ("FilterCutoff", "OscPitch", "OscCtrl")
SHAPES = ("Triangle", "Saw", "SawDown", "Square", "SampleAndHold")
OFFSET_WORD = 0xC13A9
WAVE_POINTER = 0xC13A6
# Common block 0 word 2: the pitch depth.
PITCH_DEPTH_WORD = 0xE02EA
HEADER = "destination,shape,offset,wave_stage,pitch_depth"
TICKS = 5000


def find_synth(node: object) -> dict | None:
    """The object that holds the three synth layers of a converted program."""
    if isinstance(node, dict):
        if "layer_a" in node and "osc_mode" in node["layer_a"]:
            return node
        for value in node.values():
            found = find_synth(value)
            if found:
                return found
    return None


def edit(program: dict, destination: str, shape: str) -> dict:
    """One plain layer: filter off, no unison, no vibrato, the LFO at half amount."""
    synth = find_synth(program)
    if synth is None:
        raise ValueError("no synth layers in the program")
    synth["layer_a"].update(
        filter_on=False, unison=0, vibrato_mode=0, arp_enabled=False,
        lfo_dest=destination, lfo_shape=shape, lfo_amount=0.5,
    )  # fmt: skip
    for other in ("layer_b", "layer_c"):
        synth[other]["enabled"] = False
    return program


def probed(output: str) -> list[int]:
    """The last value of every `lle_engine_run` probe line, in order."""
    lines = [ln for ln in output.splitlines() if ln.startswith("probe ")]
    return [int(ln.split("last [")[1].split("]")[0].split()[0], 16) for ln in lines]


def row(destination: str, shape: str, words: list[int]) -> str:
    offset, stage, depth = words
    return f"{destination},{shape},{offset:08x},{stage:x},{depth:08x}"


def command(engine: Path, world: Path) -> list[str]:
    cmd = [str(engine), "--dir", str(world), "--runs", "1", "--ticks", str(TICKS)]
    cmd += ["--keep-boot-ports", "--note-on", "2000:60:100", "--fx-reverb", "off"]
    cmd += ["--fx-routing", "firmware", "--master-clock"]
    for address in (OFFSET_WORD, WAVE_POINTER, PITCH_DEPTH_WORD):
        cmd += ["--probe", f"pno2:{address:#x}:1"]
    return cmd


def run_one(ns: argparse.Namespace, case: tuple[str, str]) -> str:  # pragma: no cover
    destination, shape = case
    work = ns.work / f"{destination}_{shape}"
    work.mkdir(parents=True, exist_ok=True)
    plain, edited, out = work / "a.json", work / "b.json", work / "p.ns4p"
    convert = [str(ns.ns4), "convert"]
    subprocess.run([*convert, str(ns.program), "--to-json", str(plain)], check=True,
                   capture_output=True)  # fmt: skip
    edited.write_text(json.dumps(edit(json.loads(plain.read_text()), destination, shape)))
    subprocess.run([*convert, str(edited), "--to-ns4p", str(out)], check=True, capture_output=True)
    vs.build_world(work / "world", ns.lle_dir, out)
    run = subprocess.run(command(ns.engine, work / "world"), check=True, capture_output=True,
                         text=True)  # fmt: skip
    shutil.rmtree(work, ignore_errors=True)
    return row(destination, shape, probed(run.stdout))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    for name in ("--lle-dir", "--ns4", "--engine", "--program", "--work", "--out"):
        ap.add_argument(name, type=Path, required=True)
    ns = ap.parse_args(argv)
    cases = [(d, s) for d in DESTINATIONS for s in SHAPES]
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(lambda c: run_one(ns, c), cases))
    ns.out.write_text("\n".join([HEADER, *rows]) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
