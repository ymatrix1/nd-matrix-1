#!/usr/bin/env python3
"""Group the full-sound census by synth filter type and oscillator family, and test each
engine's oracle level for host scale (bean ns4-7d2q).

    uv run python tools/lle_census_families.py --csv docs/research/data/X.csv \
        --index W/index.jsonl --out docs/research/data/X-families.csv

`--csv` is the output of `lle_census_metrics.py measure`, `--index` the work directory index
(its `synth` cells are `mode/wave/filter/on|off/uN`, one per sounding layer). The output keeps
the census order (worst first) and adds `filter` and `family`; the tables go to stdout. Numbers
and program names only (D20, D128). EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import statistics
import sys
from pathlib import Path

KEEP = ("rank", "slug", "engines", "status", "group", "cause", "score", "level_rel")
METRICS = ("wet_colour", "wet_colour9", "wet_tail", "wet_width")
#: ASSUMED: the host-scale bounds of bean ns4-7d2q (`census_level_law.py`).
SPREAD_DB, MIN_CORR = 6.0, 0.7


def one_of(values: list[str]) -> str:
    """The value shared by every layer, `mixed` when they differ, empty without a layer."""
    seen = set(values)
    return "" if not seen else seen.pop() if len(seen) == 1 else "mixed"


def filter_and_family(layers: list[str]) -> tuple[str, str]:
    """`(filter type, oscillator family)` of the `synth` cell of an index row."""
    parts = [x.split("/") for x in layers]
    filters = [p[2] if p[3] == "on" else "off" for p in parts]
    return one_of(filters), one_of([f"{p[0]}/{p[1]}" for p in parts])


def join(rows: list[dict], index: list[dict]) -> list[dict]:
    """Census rows with `filter` and `family` from the index, in the census order."""
    layers = {r["slug"]: r.get("synth", []) for r in index if "slug" in r}
    out = []
    for r in rows:
        kind, family = filter_and_family(layers.get(r["slug"], []))
        kept = {k: r[k] for k in (*KEEP, *METRICS)}
        out.append(kept | {"filter": kind, "family": family})
    return out


def median(rows: list[dict], key: str) -> str:
    values = [float(r[key]) for r in rows if r[key] != ""]
    return f"{statistics.median(values):.1f}" if values else ""


def group_table(rows: list[dict], key: str, smallest: int = 1) -> list[str]:
    """Median gaps per value of `key` over the scored rows with a synth layer."""
    by: dict[str, list[dict]] = {}
    for r in rows:
        if r[key] and r["score"]:
            by.setdefault(r[key], []).append(r)
    lines = [
        f"| {key} | programs | over a limit | level dB | colour dB | below 9 kHz dB "
        "| tail dB | width dB |",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for name, group in sorted(by.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        if len(group) < smallest:
            continue
        over = sum(float(r["score"]) > 1.0 for r in group)
        cells = [median(group, k) for k in ("level_rel", *METRICS)]
        lines.append(f"| {name} | {len(group)} | {over} | " + " | ".join(cells) + " |")
    return lines


def correlation(a: list[float], b: list[float]) -> float:
    """Pearson correlation, NaN when a side is constant or short."""
    if len(a) < 3 or len(set(a)) < 2 or len(set(b)) < 2:
        return math.nan
    return statistics.correlation(a, b)


def host_scale(rows: list[dict]) -> list[dict]:
    """Per oracle configuration and engine set: offset, spread and correlation of the level."""
    by: dict[tuple[str, str], list[dict]] = {}
    for r in rows:
        if r["status"] == "ok":
            by.setdefault((r["config"], r["engines"]), []).append(r)
    out = []
    for (config, engines), group in sorted(by.items(), key=lambda kv: -len(kv[1])):
        native = [float(r["native_level"]) for r in group]
        oracle = [float(r["oracle_level"]) for r in group]
        gaps = [n - o for n, o in zip(native, oracle, strict=True)]
        sd = statistics.stdev(gaps) if len(gaps) > 1 else math.nan
        corr = correlation(native, oracle)
        out.append(
            {
                "config": config,
                "engines": engines,
                "n": len(group),
                "offset": statistics.median(gaps),
                "sd": sd,
                "corr": corr,
                "host_scale": sd < SPREAD_DB and corr >= MIN_CORR,
            }
        )
    return out


def host_table(found: list[dict], smallest: int = 5) -> list[str]:
    lines = [
        "| oracle | engines | programs | median gap dB | SD dB | correlation | host scale |",
        "|---|---|---:|---:|---:|---:|---|",
    ]
    for f in found:
        if f["n"] < smallest:
            continue
        lines.append(
            f"| {f['config']} | {f['engines']} | {f['n']} | {f['offset']:.1f} | {f['sd']:.1f} "
            f"| {f['corr']:.2f} | {'yes' if f['host_scale'] else 'no'} |"
        )
    return lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--csv", type=Path, required=True)
    ap.add_argument("--index", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    with ns.csv.open(newline="") as f:
        rows = list(csv.DictReader(f))
    index = [json.loads(x) for x in ns.index.read_text().splitlines() if x.strip()]
    joined = join(rows, index)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, [*KEEP, *METRICS, "filter", "family"], lineterminator="\n")
        w.writeheader()
        w.writerows(joined)
    tables = [
        group_table(joined, "filter"),
        group_table(joined, "family", smallest=3),
        host_table(host_scale(rows)),
    ]
    print("\n\n".join("\n".join(t) for t in tables))
    return 0


if __name__ == "__main__":
    sys.exit(main())
