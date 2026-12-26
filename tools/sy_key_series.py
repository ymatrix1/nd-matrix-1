#!/usr/bin/env python3
"""The messages the SY chip gets for key down, hold and release (bean `ns4-af6y`).

Runs `lle_engine_run --dump-msgs` once with no key and once per key script, on a `SAMPLES` program
with its sample bound, and subtracts the no-key run from each: what is left in `sy.msgs` is the key
series, with the SY pass of every message. PNO core 2 writes to the key words
`DM(0xC1DCC .. 0xC1DCE)` are counted too, to show that each release reached the firmware.

    cargo build --release -p nord-tools --bin lle_engine_run
    uv run python tools/sy_key_series.py --lle-dir DIR --work W --backup BK.ns4b \\
        --program "Bank A/Acoustic Guitar" --program ... --out docs/research/data/sy-key-series.csv

`DIR` is the image directory of `lle_full_census.py`. `--programs` defaults to
`factory_programs/Program`. The CSV holds addresses, passes and the SY state names, no sample
words (D20).
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import re
import subprocess
import zipfile
from collections import Counter
from pathlib import Path

import lle_full_census as lfc

RECORD, STRIDE, VOICES = 0x92400, 0x38, 56
# EMPIRICAL (this probe): the offsets a note writes run from `+0x0A` to `+0x3B`, past the stride,
# so a voice's words are those from `+0x08` on.
FIRST_FIELD = 0x8
STATE_FIELD = 0x14
# VERIFIED (`docs/research/sy-live-chip.md` s2): the voice state words.
STATES = {
    0x1C0794: "reset",
    0x1C07B0: "idle",
    0x1C07CD: "prepare",
    0x1C0811: "waiting",
    0x1C083C: "release",
    0x1C084C: "go",
    0x1C0851: "playing",
}
KEY_WORDS = range(0xC1DCC, 0xC1DCF)
TICKS, DOWN, UP = 9000, 1500, 6000
# `lle_engine_run` events of each script.
SCRIPTS = {
    "held": [f"--note-on {DOWN}:60:100"],
    "released": [f"--note-on {DOWN}:60:100", f"--note-off {UP}:60"],
    "velocity30": [f"--note-on {DOWN}:60:30", f"--note-off {UP}:60"],
    "chord": [f"--note-on {DOWN + 20 * i}:{k}:100" for i, k in enumerate((60, 64, 67))]
    + [f"--note-off {UP}:{k}" for k in (60, 64, 67)],
    "repeat": [f"--note-on {t}:60:100" for t in (DOWN, 4500)]
    + [f"--note-off {t}:60" for t in (3000, UP)],
    "pedal": [
        f"--cc {DOWN - 100}:64:127",
        f"--note-on {DOWN}:60:100",
        "--note-off 3000:60",
        f"--cc {UP}:64:0",
    ],
}
MSG = re.compile(r"--msg (\d+):(0x[0-9a-f]+)=(0x[0-9a-f]+)")
FIELDS = ["program", "script", "n", "rel_pass", "voice", "offset", "address", "state"]


def parse_msgs(text: str) -> list[tuple[int, int, int]]:
    """`(pass, address, value)` of a `NAME.msgs` dump."""
    return [(int(p), int(a, 16), int(v, 16)) for p, a, v in MSG.findall(text)]


def added(run: list[tuple], base: list[tuple]) -> list[tuple]:
    """Messages of `run` that `base` does not have, in order (a multiset difference)."""
    left = Counter(base)
    out = []
    for m in run:
        if left[m]:
            left[m] -= 1
        else:
            out.append(m)
    return out


def voice_of(address: int) -> tuple[str, str]:
    """`(voice, record offset)` of a voice record word; blanks for a global word."""
    k = (address - RECORD - FIRST_FIELD) // STRIDE
    if not 0 <= k < VOICES:
        return ("", "")
    return (str(k), f"{address - RECORD - k * STRIDE:#x}")


def rows_for(program: str, script: str, messages: list[tuple]) -> list[dict[str, str]]:
    start = messages[0][0] if messages else 0
    rows = []
    for n, (tick_pass, address, value) in enumerate(messages):
        voice, offset = voice_of(address)
        is_state = offset == f"{STATE_FIELD:#x}"
        rows.append(
            {
                "program": program,
                "script": script,
                "n": str(n),
                "rel_pass": str(tick_pass - start),
                "voice": voice,
                "offset": offset,
                "address": f"{address:#x}",
                "state": STATES.get(value, "other") if is_state else "",
            }
        )
    return rows


def sample_options(backup: Path, sounds: dict, work: Path) -> list[str]:
    """Extracts the program's `.nsmp4` files and binds them to their layers."""
    args: list[str] = []
    with zipfile.ZipFile(backup) as archive:
        for layer in "abc":
            member = sounds.get(f"synth_{layer}")
            if not member:
                continue
            path = work / f"sample_{layer}.nsmp4"
            path.write_bytes(archive.read(member))
            if not args:
                args += ["--sample", str(path)]
            args += ["--sample-layer", f"{layer}={path}"]
    return args


def sounds_of(ns4: Path, backup: Path, entry: str) -> dict[str, str]:
    """The `synth_x` sample members `ns4 render-patch` resolves for `entry`."""
    cmd = [str(ns4), "render-patch", entry, "--backup", str(backup), "--frames", "1"]
    out = subprocess.run(cmd, check=True, capture_output=True, text=True).stdout  # noqa: S603
    return dict(re.findall(r'(synth_[abc]): Some\("([^"]+)"\)', out))


def run(exe: Path, world: Path, options: list[str], dump: Path) -> tuple[list, list]:
    cmd = [str(exe), "--dir", str(world), "--runs", "1", "--ticks", str(TICKS)]
    cmd += ["--keep-boot-ports", "--volume", "127", "--fx-reverb", "off"]
    cmd += ["--fx-routing", "firmware", "--master-clock", "--dump-msgs", str(dump), *options]
    env = os.environ | lfc.ORACLE_ENV
    subprocess.run(cmd, check=True, capture_output=True, env=env)  # noqa: S603
    return tuple(parse_msgs((dump / f"{n}.msgs").read_text()) for n in ("sy", "pno2"))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware and bank
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--programs", type=Path, default=Path("factory_programs/Program"))
    ap.add_argument("--program", action="append", required=True, help="Bank X/Name")
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ap.add_argument("--ns4", type=Path, default=Path("target/release/ns4"))
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    rows, summary = [], []
    for entry in ns.program:
        name = entry.split("/")[-1]
        work = ns.work / name.replace(" ", "_")
        work.mkdir(parents=True, exist_ok=True)
        sounds = sounds_of(ns.ns4, ns.backup, f"Program/{entry}.ns4p")
        samples = sample_options(ns.backup, sounds, work)
        row = {"engines": ["sample"], "sample": True, "slug": "w"}
        row["program"] = str(ns.programs / f"{entry}.ns4p")
        lfc.build_world(work / "world", ns.lle_dir, row, "wet")
        base_sy, base_pno = run(ns.exe, work / "world", samples, work / "none")
        for script, events in SCRIPTS.items():
            options = [*samples, *(x for e in events for x in e.split())]
            sy, pno = run(ns.exe, work / "world", options, work / script)
            key = added(sy, base_sy)
            words = sum(1 for _, a, _ in added(pno, base_pno) if a in KEY_WORDS)
            rows += rows_for(name, script, key)
            missing = len(added(base_sy, sy))
            summary.append(
                {"program": name, "script": script, "sy": len(key), "missing": missing}
                | {"pno2_key_words": words}
            )
            print(json.dumps(summary[-1]), flush=True)
    with ns.out.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
