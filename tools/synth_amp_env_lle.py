#!/usr/bin/env python3
"""Reads the synth amp envelope chain out of a full-machine run (`lle_engine_run`).

One run per (program, velocity, tick): the factory program is put in the EEPROM, note 60 is played
at tick 1500 and the amp chain word of voice 0 (PNO core 2 `DM(0xC1174)`) and the velocity gain
word (`DM(0xC10B4)`) are probed at the end. The rows hold numbers only, never firmware bytes
(D20, D128). Result and reading: `docs/research/synth-amp-env-lle.md`.

    python tools/synth_amp_env_lle.py --runner target/release/lle_engine_run --lle-dir DIR \
        --programs factory/Program --work W --out docs/research/data/synth-amp-env-lle.csv
"""

from __future__ import annotations

import argparse
import csv
import os
import shutil
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import synth_voice_stage as vs

# VERIFIED: PNO core 2 words of voice 0 (OS v1.66), `synth_voice_stage.py` recomputes the output
# stage from them (test `tools/tests/test_synth_voice_stage.py`).
AMP_CHAIN = 0xC1174
VELOCITY_GAIN = 0xC10B4
NOTE_ON = 1500
NOTE_OFF = 3000
FIELDS = ("kind", "program", "index", "velocity", "tick0", "y0", "tick1", "y1", "velocity_gain")

# (kind, program, stored rate index of the phase, velocities, ticks). `attack` rows read one tick;
# `decay` and `release` rows read two, and `release` releases the key at `NOTE_OFF`.
CASES: tuple[tuple[str, str, int, tuple[int, ...], tuple[int, ...]], ...] = (
    *(
        ("attack", name, index, (127, 20), (1580,))
        for name, index in (
            ("Bank A/Grand Pad", -41),
            ("Bank A/Smooth Lead", -42),
            ("Bank B/Ballad Layer Whl", -32),
            ("Bank B/Lush 12db Pad", -24),
            ("Bank B/Replica Lead", -11),
            ("Bank C/Dyn Octave Pad", -29),
            ("Bank C/OB Fanfare", -38),
            ("Bank C/PWM Strings", -17),
            ("Bank C/Saw Horn", -18),
            ("Bank D/Glow Chords Whl", -34),
            ("Bank D/Phil Pad", -33),
            ("Bank E/Church Layer 1", -36),
            ("Bank E/Felt Clouds", -23),
            ("Bank E/Singing Upright", -45),
            ("Bank E/Square Shape Pad", -27),
            ("Bank E/Widthh", -44),
            ("Bank F/Patch Fields", -35),
            ("Bank F/Synth Clarinet", -37),
            # FM layers (layer A): the same chain. `Synth Clarinet` above is FM too.
            ("Bank B/Coral Whl", -51),
            ("Bank B/FM Cloud Whl", -19),
            ("Bank D/Rich FM Pad Whl", -34),
        )
    ),
    ("decay", "Bank A/Sine-Saw Plk Whl", 28, (100,), (1700, 2700)),
    ("decay", "Bank E/Simple Tune", 19, (100,), (1700, 2300)),
    ("decay", "Bank E/Hybrid Knock EP", 31, (100,), (1700, 3000)),
    ("decay", "Bank C/Rising Sun", 5, (100,), (1600, 2000)),
    ("decay", "Bank B/Dyn FM Keys", 30, (100,), (1700, 2700)),
    ("decay", "Bank E/Sub Surface", 26, (100,), (1700, 2700)),
    ("release", "Bank F/Synth Clarinet", -34, (100,), (3200, 3900)),
    ("release", "Bank B/FM Cloud Whl", 2, (100,), (3200, 3900)),
    ("release", "Bank E/Sub Surface", -4, (100,), (3200, 3900)),
    ("release", "Bank C/Andromeda", 20, (100,), (3200, 3900)),
    ("release", "Bank B/Warm Syn Brass", -17, (100,), (3200, 3900)),
    ("release", "Bank A/80s Sci-Fi", -16, (100,), (3200, 3900)),
)


def command(runner: Path, world: Path, velocity: int, tick: int, release: bool) -> list[str]:
    cmd = [str(runner), "--dir", str(world), "--runs", "1", "--keep-boot-ports"]
    cmd += ["--volume", "127", "--note-on", f"{NOTE_ON}:60:{velocity}"]
    if release:
        cmd += ["--note-off", f"{NOTE_OFF}:60"]
    cmd += ["--fx-reverb", "off", "--fx-routing", "firmware", "--master-clock"]
    cmd += ["--ticks", str(tick), "--probe", f"pno2:{AMP_CHAIN:#x}:1"]
    return cmd + ["--probe", f"pno2:{VELOCITY_GAIN:#x}:1"]


def words(text: str) -> tuple[float, float]:
    """(amp chain, velocity gain) from the probe lines of one run."""
    got = vs.parse_probes(text)
    missing = [a for a in (AMP_CHAIN, VELOCITY_GAIN) if not got.get(a)]
    if missing:
        raise RuntimeError("no probe line for " + ", ".join(f"{a:#x}" for a in missing))
    return vs.f32(got[AMP_CHAIN][0]), vs.f32(got[VELOCITY_GAIN][0])


def exact(x: float) -> str:
    """Nine significant digits, which round-trip a float32."""
    return f"{struct.unpack('f', struct.pack('f', x))[0]:.9g}"


def run_row(ns: argparse.Namespace, case: tuple[str, str, int, int, tuple[int, ...]]) -> dict:
    kind, program, index, velocity, ticks = case
    world = ns.work / f"{kind}_{program.replace('/', '_').replace(' ', '_')}_{velocity}"
    vs.build_world(world, ns.lle_dir, ns.programs / f"{program}.ns4p")
    env = {**os.environ, "NS4_LLE_FIR_ACCEL": "1"}
    read = []
    for tick in ticks:
        cmd = command(ns.runner, world, velocity, tick, kind == "release")
        out = subprocess.run(cmd, capture_output=True, text=True, check=True, env=env).stdout
        read.append(words(out))
    shutil.rmtree(world, ignore_errors=True)
    second = len(read) > 1
    return {
        "kind": kind,
        "program": program,
        "index": index,
        "velocity": velocity,
        "tick0": ticks[0],
        "y0": exact(read[0][0]),
        "tick1": ticks[1] if second else "",
        "y1": exact(read[1][0]) if second else "",
        "velocity_gain": exact(read[0][1]),
    }


def expand() -> list[tuple[str, str, int, int, tuple[int, ...]]]:
    return [(k, p, i, v, t) for k, p, i, velocities, t in CASES for v in velocities]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--runner", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--programs", type=Path, required=True, help="factory `Program` directory")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ns = ap.parse_args(argv)
    ns.work.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(ns.jobs) as pool:
        rows = list(pool.map(lambda c: run_row(ns, c), expand()))
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{ns.out}: {len(rows)} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
