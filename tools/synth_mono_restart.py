#!/usr/bin/env python3
"""Whether a Mono / Legato synth layer restarts its envelopes, read from a full-machine run.

One `lle_engine_run` per row: a factory program with the layer A voice bits patched is put in the
EEPROM, keys are played and the amp, filter and third envelope words of voice 0 (PNO core 2) are
probed at the last tick. The rows hold numbers only, never firmware bytes (D20, D128). Result and
reading: `docs/research/synth-voice-mode.md` section 3.

    python tools/synth_mono_restart.py --runner target/release/lle_engine_run --lle-dir DIR \
        --programs factory/Program --work W --out docs/research/data/synth-mono-restart.csv
"""

from __future__ import annotations

import argparse
import csv
import os
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import arm_voice_mode as vm
import synth_voice_stage as vs

# VERIFIED (run, v1.66): PNO core 2 words of voice 0. `amp` is the amp chain word of
# `synth_amp_env_lle.py`; `filter` and `third` are the two other words that decay with a single
# key, restart in plain Mono and stay in Legato.
WORDS = {"amp": 0xC1174, "filter": 0xC1180, "third": 0xC118E}
FIELDS = ("mode", "case", "tick", *WORDS, "program")
# Short decay: the level a restart returns to is away from the decayed one.
DECAY = "Bank A/Sine-Saw Plk Whl"
# Slow attack: a restart from zero and one from the current level differ.
SLOW = "Bank B/Replica Lead"
# An FM and a Wavetable layer, run as the analog ones.
FM = "Bank F/Synth Clarinet"
WAVE = "Bank F/Dreamy Syn Tines"
FIRST = "1500:60:100"
SECOND = "3600:64:100"
# `case -> (program, note-ons, note-offs, ticks)`
CASES = {
    "single": (DECAY, (FIRST,), (), (4000, 4600)),
    "overlap": (DECAY, (FIRST, SECOND), (), (3700, 4000, 4600, 5400)),
    "return": (DECAY, (FIRST, SECOND), ("5600:64",), (5620, 6000)),
    "released": (SLOW, (FIRST,), ("6000:60",), (6300, 6500)),
    "restruck": (SLOW, (FIRST, "6300:64:100"), ("6000:60",), (6500, 6700)),
}
for _osc, _program in (("fm", FM), ("wave", WAVE)):
    for _case in ("single", "overlap", "released", "restruck"):
        _, _ons, _offs, _ticks = CASES[_case]
        _ticks = (4000, 4600) if _case in ("single", "overlap") else (6500,)
        CASES[f"{_osc}-{_case}"] = (_program, _ons, _offs, _ticks)
MODES = {"mono": (1, 0), "legato": (0, 1)}


def jobs() -> list[tuple[str, str, int]]:
    return [(mode, case, tick) for mode in MODES for case, c in CASES.items() for tick in c[3]]


def command(runner: Path, world: Path, case: str, tick: int) -> list[str]:
    _, ons, offs, _ = CASES[case]
    cmd = [str(runner), "--dir", str(world), "--runs", "1", "--keep-boot-ports", "--volume", "127"]
    for on in ons:
        cmd += ["--note-on", on]
    for off in offs:
        cmd += ["--note-off", off]
    cmd += ["--fx-reverb", "off", "--fx-routing", "firmware", "--master-clock"]
    cmd += ["--ticks", str(tick)]
    for address in WORDS.values():
        cmd += ["--probe", f"pno2:{address:#x}:1"]
    return cmd


def levels(text: str) -> dict[str, str]:
    got = vs.parse_probes(text)
    missing = [a for a in WORDS.values() if not got.get(a)]
    if missing:
        raise RuntimeError("no probe line for " + ", ".join(f"{a:#x}" for a in missing))
    return {name: f"{vs.f32(got[a][0]):.6f}" for name, a in WORDS.items()}


def run_row(ns: argparse.Namespace, job: tuple[str, str, int]) -> dict:  # pragma: no cover
    mode, case, tick = job
    name = CASES[case][0]
    mono, legato = MODES[mode]
    program = ns.work / f"{mode}_{case}_{tick}.ns4p"
    source = (ns.programs / f"{name}.ns4p").read_bytes()
    program.write_bytes(vm.patch_program(source, mono=mono, legato=legato))
    world = ns.work / f"{mode}_{case}_{tick}"
    vs.build_world(world, ns.lle_dir, program)
    env = {**os.environ, "NS4_LLE_FIR_ACCEL": "1"}
    cmd = command(ns.runner, world, case, tick)
    out = subprocess.run(cmd, capture_output=True, text=True, check=True, env=env).stdout
    shutil.rmtree(world, ignore_errors=True)
    program.unlink()
    return {"mode": mode, "case": case, "tick": tick, "program": name, **levels(out)}


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--runner", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--programs", type=Path, required=True, help="factory `Program` directory")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ns = ap.parse_args(argv)
    ns.work.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(ns.jobs) as pool:
        rows = list(pool.map(lambda j: run_row(ns, j), jobs()))
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{ns.out}: {len(rows)} rows")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
