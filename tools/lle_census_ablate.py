#!/usr/bin/env python3
"""Which synth sub-system carries the effects-off gap of the full-sound census?

Renders the synth programs of a finished census (`lle_full_census.py`) again with one sub-system
off (`lle_census_native --ablate filter|unison|mod`) on BOTH sides, effects off, and compares the
gap with the one of the whole program. A gap that leaves with a sub-system belongs to it.

    uv run python tools/lle_census_ablate.py --work W --lle-dir DIR --backup BK.ns4b --out X.csv

Run it in the environment of the census (`NS4_WAVE_TABLES` turns defaults on): it first renders
without an ablation and stops unless that gives the census audio back. Only programs the ablation
changes are run. A resumed run keeps the oracle renders only of the same binaries and environment.
`W/abl/` holds vendor-derived files and audio.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import os
import shutil
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_audio as au
import lle_census_metrics as cm
import lle_full_census as fc
import lle_tiers

KINDS = ("filter", "unison", "mod")
METRICS = ("level", "colour", "tail", "width")
FIELDS = ["ablation", "slug", "oracle_moved", "native_moved"] + [
    f"{s}_{m}" for s in ("base", "abl") for m in METRICS
]


def synth_programs(rows: list[dict], engines: tuple[tuple[str, ...], ...]) -> list[dict]:
    return [r for r in rows if "error" not in r and tuple(r["engines"]) in engines]


def changed(work: Path, out: Path, rows: list[dict]) -> list[dict]:
    """Ablated index rows whose program file differs from the census one."""
    keep = []
    for row in rows:
        original = work / "progs" / Path(row["program"]).name
        if Path(row["program"]).read_bytes() != original.read_bytes():
            keep.append(row)
    return keep


def stamp(ns: argparse.Namespace) -> str:
    """Identity of what an ablation render comes from: both binaries, the oracle's images, the
    wave tables, the oracle's switches and the SHARC tier."""
    parts = [os.environ.get("NS4_WAVE_TABLES", ""), " ".join(lle_tiers.flags())]
    parts += [f"{n}={os.environ[n]}" for n in fc.ORACLE_SWITCHES if os.environ.get(n)]
    files = [ns.bin / name for name in ("lle_census_native", "lle_engine_run")]
    files += sorted(ns.lle_dir.glob("*/*.bin"))
    for path in files:
        parts.append(f"{path.name} {hashlib.sha256(path.read_bytes()).hexdigest()}")
    return "\n".join(parts)


def fresh_dir(out: Path, identity: str) -> None:
    """Keeps `out` only when it was made from `identity`."""
    mark = out / "stamp"
    if out.exists() and (not mark.exists() or mark.read_text() != identity):
        shutil.rmtree(out)
    out.mkdir(parents=True, exist_ok=True)
    mark.write_text(identity)


def rendered(rows: list[dict]) -> list[dict]:
    """The index rows of programs the native side rendered; the others are reported."""
    for r in rows:
        if "error" in r:
            print(f"native render failed: {r['entry']}: {r['error']}", file=sys.stderr)
    return [r for r in rows if "error" not in r]


def check_oracle(ns: argparse.Namespace) -> None:
    """Stops unless the census oracle renders came from the oracle the ablations will use."""
    mark = ns.work / "oracle.stamp"
    now = fc.oracle_stamp(ns.lle_dir, (ns.bin / "lle_engine_run").resolve())
    if not mark.exists() or mark.read_text() != now:
        raise SystemExit(f"{ns.work} was not rendered by this oracle: rerun the census")


def native_render(ns: argparse.Namespace, out: Path, base: list[dict], extra: list[str]) -> None:
    if not (out / "sounds").exists():
        (out / "sounds").symlink_to((ns.work / "sounds").resolve())
    only = out / "only.txt"
    only.write_text("".join(f"{r['entry']}\n" for r in base))
    cmd = fc.native_command(ns.bin / "lle_census_native", ns.backup, out, ns.jobs, only)
    subprocess.run(cmd + extra, check=True, capture_output=True)


def differing(work: Path, out: Path, rows: list[dict]) -> list[str]:
    """Programs whose effects-off render in `out` is not the census one."""
    names = [(r["slug"], f"{r['slug']}.{fc.native_variant(r, 'dry')}.wav") for r in rows]
    return [
        slug
        for slug, name in names
        if not (out / "native" / name).exists()
        or (out / "native" / name).read_bytes() != (work / "native" / name).read_bytes()
    ]


def check_baseline(ns: argparse.Namespace, base: list[dict]) -> None:
    """Stops unless the engine without an ablation still gives the census audio."""
    out = ns.work / "abl" / "none"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    native_render(ns, out, base, [])
    changed_slugs = differing(ns.work, out, base)
    shutil.rmtree(out)
    if changed_slugs:
        raise SystemExit(
            f"{len(changed_slugs)} programs differ from the census without an ablation "
            f"(first: {changed_slugs[0]}): rebuilt binary or another NS4_WAVE_TABLES"
        )


def dry_gaps(work: Path, row: dict, median: float) -> dict | None:
    """Effects-off gaps of one program of a census directory, `None` when a side is silent."""
    source = "wet" if fc.has_no_effects(row) else "dry"
    if not fc.done(work, row["slug"], source):
        return None
    oracle = au.measure(au.read_wav(fc.paths(work, row["slug"], source)[0]))
    name = f"{row['slug']}.{fc.native_variant(row, 'dry')}.wav"
    native = au.measure(au.read_wav(work / "native" / name))
    if au.silent(oracle) or au.silent(native):
        return None
    g = au.compare(native, oracle)
    g["level"] -= median
    return {k: g[k] for k in METRICS}


def moved(before: Path, after: Path) -> float:
    """How far the ablation moves one side: the colour gap between its two renders (dB)."""
    return au.compare(au.measure(au.read_wav(after)), au.measure(au.read_wav(before)))["colour"]


def sides_moved(work: Path, out: Path, whole: dict, row: dict) -> dict[str, str]:
    """`oracle_moved` and `native_moved` of one program, effects off."""
    oracle = [
        fc.paths(d, r["slug"], "wet" if fc.has_no_effects(r) else "dry")[0]
        for d, r in ((work, whole), (out, row))
    ]
    native = [
        d / "native" / f"{r['slug']}.{fc.native_variant(r, 'dry')}.wav"
        for d, r in ((work, whole), (out, row))
    ]
    return {"oracle_moved": f"{moved(*oracle):.1f}", "native_moved": f"{moved(*native):.1f}"}


def excess(gap: dict) -> float:
    return sum(max(abs(gap[m]) / cm.LIMITS[m] - 1.0, 0.0) for m in METRICS)


def run_kind(ns: argparse.Namespace, kind: str, base: list[dict], median: float) -> list[dict]:
    out = ns.work / "abl" / kind
    fresh_dir(out, stamp(ns))
    native_render(ns, out, base, ["--ablate", kind])
    rows = changed(ns.work, out, rendered(fc.load_index(out)))
    pending = [r for r in rows if not fc.has_no_effects(r) and not fc.done(out, r["slug"], "dry")]
    pending += [r for r in rows if fc.has_no_effects(r) and not fc.done(out, r["slug"], "wet")]
    exe = (ns.bin / "lle_engine_run").resolve()

    def one(row: dict) -> None:
        variant = "wet" if fc.has_no_effects(row) else "dry"
        fc.run_oracle(out, ns.lle_dir, exe, row, variant)

    with ThreadPoolExecutor(ns.jobs) as pool:
        list(pool.map(one, pending))
    whole = {r["slug"]: r for r in base}
    result, skipped = [], []
    for row in rows:
        before = dry_gaps(ns.work, whole[row["slug"]], median)
        after = dry_gaps(out, row, median)
        if before is None or after is None:
            skipped.append(row["slug"])
            continue
        r = {"ablation": kind, "slug": row["slug"]}
        r |= sides_moved(ns.work, out, whole[row["slug"]], row)
        r |= {f"base_{m}": f"{before[m]:.1f}" for m in METRICS}
        r |= {f"abl_{m}": f"{after[m]:.1f}" for m in METRICS}
        result.append(r)
    if skipped:
        note = f"{kind}: {len(skipped)} programs left out (oracle failed or a side is silent)"
        print(f"{note}: {' '.join(skipped)}", file=sys.stderr)
    return result


def summarise(rows: list[dict]) -> list[str]:
    """Markdown table: per ablation the median gaps before and after, and the excess it removes."""
    lines = [
        "| off on both sides | programs | colour dB | colour off dB | width dB | width off dB "
        "| level dB | level off dB | excess removed |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for kind in KINDS:
        m = [r for r in rows if r["ablation"] == kind]
        if not m:
            continue
        med = lambda side, k: statistics.median(abs(float(r[f"{side}_{k}"])) for r in m)  # noqa: B023,E731
        side = lambda r, s: {k: float(r[f"{s}_{k}"]) for k in METRICS}  # noqa: E731
        before = sum(excess(side(r, "base")) for r in m)
        removed = before - sum(excess(side(r, "abl")) for r in m)
        cells = [med("base", "colour"), med("abl", "colour"), med("base", "width")]
        cells += [med("abl", "width"), med("base", "level"), med("abl", "level")]
        share = 100.0 * removed / before if before else 0.0
        lines.append(
            f"| {kind} | {len(m)} | "
            + " | ".join(f"{c:.1f}" for c in cells)
            + f" | {removed:.1f} ({share:.0f}%) |"
        )
    return lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--jobs", type=int, default=4)
    ns = ap.parse_args(argv)
    ns.work = ns.work.resolve()
    index = fc.load_index(ns.work)
    measured = [cm.measure_row(ns.work, r) for r in index if "error" not in r]
    median = cm.medians(measured).get("fw", 0.0)
    base = synth_programs(index, (("synth",),))
    check_oracle(ns)
    check_baseline(ns, base)
    rows: list[dict] = []
    for kind in KINDS:
        rows += run_kind(ns, kind, base, median)
        with ns.out.open("w", newline="") as f:
            w = csv.DictWriter(f, FIELDS, lineterminator="\n")
            w.writeheader()
            w.writerows(rows)
        print("\n".join(summarise(rows)), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
