#!/usr/bin/env python3
"""Gaps of the `SHAPE` saw programs to the LLE per switch set (`synth-osc-env-attack.md` s3).

Renders the native side of the programs of a finished `lle_full_census.py` work directory once per
switch set and measures each against the same oracle renders. `--anchor` is the level gap taken
off every program: a fixed 10 dB, near the census median dry gap (EMPIRICAL).

    export NS4_WAVE_TABLES=OS-UPDATE-FILE
    uv run python tools/synth_shape_saw_gaps.py --work W --backup BK.ns4b --out X.csv
"""

from __future__ import annotations

import argparse
import csv
import sys
from pathlib import Path

import lle_census_audio as au
import lle_census_variants as cv
import lle_full_census as fc

PROGRAMS = (
    "Bank_A__Leaky_Stabs_II",
    "Bank_F__Forever_Split",
    "Bank_B__Hybrid_Strings_2",
    "Bank_D__Big_Analog_Pluck",
    "Bank_D__Calling_Whl",
)
SETS: dict[str, list[str]] = {
    "default": [],
    "fw-shape": ["--synth-fw-shape"],
    "fw-shape+linear-attack": ["--synth-fw-shape", "--synth-osc-env-linear-attack"],
    "linear-attack": ["--synth-osc-env-linear-attack"],
}
FIELDS = ("program", "switches", "variant", "level_db", "colour_db", "width_db")


def row(program: str, switches: str, variant: str, gap: dict, anchor: float) -> dict:
    """One CSV row from a `lle_census_audio.compare` result."""
    values = (gap["level"] - anchor, gap["colour"], gap["width"])
    return dict(zip(FIELDS, (program, switches, variant, *(f"{v:.1f}" for v in values))))


def native_render(ns: argparse.Namespace, name: str, flags: list[str], index: dict) -> Path:
    out = ns.work / "shape" / name
    out.mkdir(parents=True, exist_ok=True)
    if not (out / "sounds").exists():
        (out / "sounds").symlink_to(ns.work / "sounds")
    only = out / "only.txt"
    only.write_text("".join(f"{index[p]['entry']}\n" for p in PROGRAMS))
    cmd = fc.native_command(ns.bin / "lle_census_native", ns.backup, out, 1, only)
    cv.subprocess.run(cmd + flags, check=True, capture_output=True)
    return out / "native"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--anchor", type=float, default=10.0)
    ns = ap.parse_args(argv)
    ns.work = ns.work.resolve()
    index = {r["slug"]: r for r in fc.load_index(ns.work)}
    rows = []
    for name, flags in SETS.items():
        native = native_render(ns, name, flags, index)
        for program in PROGRAMS:
            for variant in ("wet", "dry"):
                source = "wet" if fc.has_no_effects(index[program]) else variant
                oracle = au.measure(au.read_wav(fc.paths(ns.work, program, source)[0]))
                wav = native / f"{program}.{fc.native_variant(index[program], variant)}.wav"
                gap = au.compare(au.measure(au.read_wav(wav)), oracle)
                rows.append(row(program, name, variant, gap, ns.anchor))
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{len(rows)} rows written to {ns.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
