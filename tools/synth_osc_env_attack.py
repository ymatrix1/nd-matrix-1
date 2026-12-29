#!/usr/bin/env python3
"""The shape of the osc envelope attack on the full machine (`synth-osc-env-attack.md`).

Holds note 60 on a factory program in `lle_engine_run` and reads the level of the layer A osc
envelope chain, `DM(0xC118E)` of PNO core 2, at set fractions of the displayed attack time. Each
reading is compared with a straight line that reaches 1.0 at that time and with the native
default, an exponential approach with that time as its constant.

    export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
    uv run python tools/synth_osc_env_attack.py --work W --lle-dir DIR --out X.csv \
        --program Bank_A__Leaky_Stabs_II:31

`W` and `DIR` are the work and image directories of `lle_full_census.py`. `W` holds vendor
programs: keep it out of the repository. The CSV holds program names and numbers only.
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import lle_full_census as fc

#: PNO core 2 level word of the layer A osc envelope chain (`synth_osc_env_pitch.py`).
LEVEL_WORD = 0xC118E
#: Fractions of the displayed attack time that are read.
FRACTIONS = (0.25, 0.5, 0.75)
FIELDS = ("program", "attack_ms", "tick", "lle", "linear", "exponential")
TICKS_PER_MS = 24.0


def ticks_of(attack_ms: float) -> list[int]:
    """The run lengths that end at `FRACTIONS` of the attack after the note on."""
    return [fc.NOTE_ON + max(1, round(f * attack_ms * TICKS_PER_MS)) for f in FRACTIONS]


def laws(attack_ms: float, tick: int) -> tuple[float, float]:
    """`(linear, exponential)` level at `tick` of a note on at `NOTE_ON`."""
    x = (tick - fc.NOTE_ON) / TICKS_PER_MS / attack_ms
    return min(x, 1.0), 1.0 - math.exp(-x)


def level_of(report: str) -> float:
    """The last word of the `--probe` line of the run report."""
    m = re.search(r"^probe pno2:0xc118e\+1:.*last \[([0-9a-f]{8})\]$", report, re.M)
    if not m:
        raise ValueError("no probe line in the run report")
    return word_float(int(m.group(1), 16))


def word_float(word: int) -> float:
    return memoryview(word.to_bytes(4, "little")).cast("f")[0]


def read_level(work: Path, lle_dir: Path, exe: Path, row: dict, tick: int) -> float:
    world = work / "world" / f"{row['slug']}.attack"
    try:
        fc.build_world(world, lle_dir, row, "dry")
        cmd = [str(exe), "--dir", str(world), *fc.oracle_config(row, "dry")]
        cmd[cmd.index("--ticks") + 1] = str(tick)
        cmd += ["--probe", f"pno2:{LEVEL_WORD:#x}:1", "--wav", str(world / "out.wav")]
        env = fc.oracle_env(row, dict(os.environ))
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=fc.TIMEOUT_S, env=env)
        if r.returncode:
            raise SystemExit(r.stderr[-600:])
        return level_of(r.stdout + r.stderr)
    finally:
        shutil.rmtree(world, ignore_errors=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--program", action="append", required=True, help="slug:attack_ms")
    ns = ap.parse_args(argv)
    rows = {r["slug"]: r for r in map(json.loads, (ns.work / "index.jsonl").open())}
    exe = (ns.bin / "lle_engine_run").resolve()
    out = []
    for spec in ns.program:
        slug, _, ms = spec.rpartition(":")
        attack_ms = float(ms)
        for tick in ticks_of(attack_ms):
            lle = read_level(ns.work.resolve(), ns.lle_dir, exe, rows[slug], tick)
            linear, exponential = laws(attack_ms, tick)
            values = (slug, attack_ms, tick, f"{lle:.4f}", f"{linear:.4f}", f"{exponential:.4f}")
            out.append(dict(zip(FIELDS, values, strict=True)))
            print(out[-1], flush=True)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
