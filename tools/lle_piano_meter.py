"""The SMP voice level meters of a held piano note, from the LLE (issue #1721).

At note-off the ARM reads these meters back from the SMP (`DM 0x92772`, four signed dB bytes per
word, `0xA0` = -96 for a free voice) and turns the key-up sample down by the note's. This tool
holds one note in `lle_engine_run` for several lengths and prints the loudest meter byte at the
end of each run.

    python tools/lle_piano_meter.py --bin target/release --lle-dir DIR --backup BK.ns4b \
        --entry "Program/Bank A/Velvet Grand.ns4p" --work W --seconds 0.1 0.5 1 2 4

`W` holds vendor-derived programs and sounds: keep it out of the repository (D20, D128).
Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
from pathlib import Path

import lle_full_census as census

#: First SMP word of the meters and how many words a run samples.
METER_WORD, METER_WORDS = 0x92772, 4
#: ARM timer ticks per second.
TICKS_PER_SECOND = 24_000


def meter_levels(report: str) -> list[int]:
    """The live meter bytes (dB, signed) of the probe line of a `lle_engine_run` report."""
    found = re.search(rf"probe smp:{METER_WORD:#x}\+\d+.*last \[([0-9a-f ]+)\]", report)
    if not found:
        raise ValueError("no meter probe in the report")
    levels = []
    for word in found.group(1).split():
        for byte in bytes.fromhex(word):
            level = byte - 256 if byte > 127 else byte
            if level != -96:
                levels.append(level)
    return levels


def held_events(velocity: int) -> list[str]:
    """A note that is struck and never released."""
    return [f"{census.NOTE_ON}:on:{census.NOTE}:{velocity}"]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    for name in ("bin", "lle-dir", "backup", "work"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--entry", required=True)
    ap.add_argument("--velocity", type=int, default=90)
    ap.add_argument("--seconds", type=float, nargs="+", default=[0.1, 0.5, 1.0, 2.0, 4.0])
    a = ap.parse_args(argv)
    a.work.mkdir(parents=True, exist_ok=True)
    entries = a.work / "entries.txt"
    entries.write_text(a.entry + "\n")
    base = a.work / "native"
    cmd = census.native_command(a.bin / "lle_census_native", a.backup, base, 1, entries)
    subprocess.run(cmd, check=True, capture_output=True)
    row = census.load_index(base)[0]
    for seconds in a.seconds:
        census.TICKS = census.NOTE_ON + round(seconds * TICKS_PER_SECOND)
        world = a.work / "world"
        census.build_world(world, a.lle_dir, row, "dry")
        run = [str((a.bin / "lle_engine_run").resolve()), "--dir", str(world)]
        run += census.oracle_config(row, "dry", held_events(a.velocity))
        run += ["--probe", f"smp:{METER_WORD:#x}:{METER_WORDS}"]
        out = subprocess.run(
            run,
            check=True,
            capture_output=True,
            text=True,
            env={**os.environ, **census.ORACLE_ENV},
        )
        levels = meter_levels(out.stdout + out.stderr)
        print(f"{seconds:5.2f} s  loudest {max(levels, default=-96)} dB  live {levels}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
