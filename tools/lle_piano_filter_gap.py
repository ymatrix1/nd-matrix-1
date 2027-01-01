#!/usr/bin/env python3
"""Attribute the piano filter gap against the LLE (`ns4-pflt`).

The LLE runs the firmware's layer filter (section 0: the sound's de-emphasis, sections 1..11:
the `kEq` timbre row). The native core has one opt-in for each. This renders the native side of a
`lle_full_census.py` work directory with neither, each and both, measures every variant against the
same oracle renders, and writes one CSV row per program (numbers only, D20).

    NS4_WAVE_TABLES="<os-update>.exe" python tools/lle_piano_filter_gap.py \\
        --work W --backup BK.ns4b --bin target/release --out gap.csv

`W` must hold a finished `lle_full_census.py run` of the programs. The OS file is required: without
it `--firmware-piano-timbre` plays the per-note gain and no filter.

Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import csv
import os
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

import lle_census_metrics as metrics
import lle_full_census as census

#: Variant name to the `lle_census_native` switches; `off` is the shipped default.
VARIANTS = {
    "off": [],
    "timbre": ["--firmware-piano-timbre"],
    "deemph": ["--firmware-piano-deemphasis"],
    "both": ["--firmware-piano-timbre", "--firmware-piano-deemphasis"],
}
COLUMNS = ("dry_colour", "wet_colour", "dry_level", "wet_level")
#: A change of a colour gap under this is called equal. ASSUMED: twice the CSV rounding.
STEP_DB = 0.2


def verdict(off: str, on: str, step: float = STEP_DB) -> str:
    """`closer`, `further` or `same` for two colour gaps as the metrics CSV holds them."""
    if not off or not on:
        return ""
    change = abs(float(on)) - abs(float(off))
    if change > step:
        return "further"
    return "closer" if change < -step else "same"


def table(measured: dict[str, dict[str, dict]]) -> list[dict]:
    """One row per program from `{variant: {slug: metrics row}}`."""
    rows = []
    for slug, base in sorted(measured["off"].items()):
        row = {k: base[k] for k in ("slug", "status", "engines", "flags")}
        for name, by_slug in measured.items():
            for column in COLUMNS:
                row[f"{name}_{column}"] = by_slug[slug][column]
        row["dry_verdict"] = verdict(row["off_dry_colour"], row["both_dry_colour"])
        row["wet_verdict"] = verdict(row["off_wet_colour"], row["both_wet_colour"])
        rows.append(row)
    return rows


def mark_tapped(rows: list[dict], index: list[dict]) -> None:
    """Writes `tapped` (1: the oracle read the piano at the layer bus, before the filter, to play
    its To Rotary route)."""
    limits = {r["slug"]: r.get("oracle_limits", []) for r in index}
    for row in rows:
        row["tapped"] = int("piano_to_rotary" in limits[row["slug"]])


def summary(rows: list[dict]) -> dict[str, dict]:
    """Per variant, the dry colour gap of the piano-only programs the filter reaches: a To Rotary
    program's oracle is tapped before the filter and is left out."""
    solo = [r for r in rows if r["engines"] == "piano" and not r["tapped"] and r["off_dry_colour"]]
    out = {}
    for name in VARIANTS:
        gaps = [abs(float(r[f"{name}_dry_colour"])) for r in solo]
        if gaps:
            out[name] = {
                "programs": len(gaps),
                "median_db": round(statistics.median(gaps), 2),
                "within_half_db": sum(g <= 0.5 for g in gaps),
                "over_4_db": sum(g > 4 for g in gaps),
            }
    return out


def native_work(work: Path, name: str, switches: list[str], ns: argparse.Namespace) -> Path:
    """A work directory with this variant's native renders and the oracle of `work`."""
    out = work / "filter-gap" / name
    render = out / "render"
    rows = census.load_index(work)
    entries = out / "entries.txt"
    out.mkdir(parents=True, exist_ok=True)
    entries.write_text("".join(f"{r['entry']}\n" for r in rows), encoding="utf-8")
    cmd = census.native_command(ns.bin / "lle_census_native", ns.backup, render, ns.jobs, entries)
    subprocess.run(cmd + switches, check=True)
    shutil.rmtree(out / "native", ignore_errors=True)
    (render / "native").rename(out / "native")
    for item in ("index.jsonl", "oracle.stamp"):
        shutil.copy(work / item, out / item)
    if not (out / "lle").exists():
        (out / "lle").symlink_to((work / "lle").resolve())
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    # two renders at a time: four ran out of 15 GB on the full piano list
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    if not os.environ.get("NS4_WAVE_TABLES"):
        sys.exit("NS4_WAVE_TABLES must name the OS update file (the timbre filter rows)")
    work = ns.work.resolve()
    measured = {}
    for name, switches in VARIANTS.items():
        out = native_work(work, name, switches, ns)
        measured[name] = {r["slug"]: metrics.measure_row(out, r) for r in census.load_index(out)}
    rows = table(measured)
    mark_tapped(rows, census.load_index(work))
    with ns.out.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    for column in ("dry_verdict", "wet_verdict"):
        counts = {v: sum(r[column] == v for r in rows) for v in ("closer", "same", "further")}
        print(column, counts)
    for name, values in summary(rows).items():
        print(name, values)
    return 0


if __name__ == "__main__":
    sys.exit(main())
