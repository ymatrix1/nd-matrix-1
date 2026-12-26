#!/usr/bin/env python3
"""Native-minus-LLE synth gaps per program, per filter type and per oscillator family.

Reads a `lle_full_census.py` work directory (`index.jsonl`) and the CSV that
`lle_census_metrics.py measure` wrote from it, both restricted to the programs with a synth
layer, and writes one row per program (derived numbers only) plus group medians into the parity
census JSON under `synth_full_sound`. Method and results: `lle-parity-census.md` s7.

    python tools/lle_synth_gap_census.py --work W --census W.csv \
        --out docs/research/data/lle-synth-gap-census.csv \
        --json docs/research/data/lle-parity-census.json --checked YYYY-MM-DD --base 'main @ x'

Gaps are native minus oracle, so positive means the native engine is louder. Groups use only
synth-only programs whose sounding layers agree on the attribute. Provenance: EMPIRICAL (one
deterministic run per program); nothing here is a firmware constant, except `ANCHOR_DB`.
Derived numbers only; no firmware bytes, programs or audio (D20, D128).
"""

from __future__ import annotations

import argparse
import csv
import json
import statistics
from pathlib import Path

#: EMPIRICAL: median dry level gap of the firmware-routing programs of the 384-program census of
#: 2026-12-23 (`wet_level - level_rel` in `native-vs-lle-full-sound-2026-12-23.csv`). The oracle's
#: absolute scale is unknown; taking the median of a synth-only run would hide a level error that
#: all synth programs share.
ANCHOR_DB = 10.1
METRICS = ("level", "colour", "low", "mid", "high", "air", "tail", "width")
SIDES = ("dry", "wet")
FIELDS = (
    ["entry", "engines", "status", "layers", "filter", "osc", "unison", "flags"]
    + [f"{side}_{m}" for side in SIDES for m in METRICS]
)  # fmt: skip
#: Table key of the programs whose sounding layers disagree on an attribute.
MIXED = "mixed"


def parse_layer(text: str) -> dict:
    """One `synth_summary` entry, `Mode/wave/Filter/on|off/uN`."""
    mode, wave, model, on, unison = text.split("/")
    return {
        "osc": mode,
        "wave": int(wave),
        "filter": model if on == "on" else "off",
        "unison": int(unison.removeprefix("u")),
    }


def common(values: list[str]) -> str:
    """The value all layers share, else `mixed`; empty without a sounding layer."""
    if not values:
        return ""
    return values[0] if len(set(values)) == 1 else MIXED


def program_row(index: dict, census: dict) -> dict:
    """The output row of one program from its index entry and its census CSV row."""
    layers = [parse_layer(t) for t in index["synth"]]
    out = dict.fromkeys(FIELDS, "")
    out.update(
        entry=index["entry"],
        engines=census["engines"],
        status=census["status"],
        layers=" ".join(index["synth"]),
        filter=common([x["filter"] for x in layers]),
        osc=common([x["osc"] for x in layers]),
        unison="yes" if any(x["unison"] for x in layers) else "no",
        flags=census["flags"],
    )
    if census["status"] != "ok":
        return out
    for side in SIDES:
        for m in METRICS:
            v = census[f"{side}_{m}"]
            if v == "":
                continue
            gap = float(v) - (ANCHOR_DB if m == "level" else 0.0)
            out[f"{side}_{m}"] = f"{gap:.1f}"
    return out


def clean(row: dict) -> bool:
    """Comparable and attributable to the synth: synth only, both sides sound."""
    return row["engines"] == "synth" and row["status"] == "ok" and row["dry_level"] != ""


def quartiles(values: list[float]) -> list[float]:
    """`[p25, median, p75]`, inclusive method."""
    if len(values) == 1:
        return values * 3
    return statistics.quantiles(values, n=4, method="inclusive")


def representative(rows: list[dict]) -> dict:
    """The program closest to the group's median dry level and colour, one layer preferred."""
    single = [r for r in rows if len(r["layers"].split()) == 1] or rows
    mid = {m: statistics.median(float(r[f"dry_{m}"]) for r in rows) for m in ("level", "colour")}

    def distance(r: dict) -> tuple[float, str]:
        return (sum(abs(float(r[f"dry_{m}"]) - v) for m, v in mid.items()), r["entry"])

    return min(single, key=distance)


def group_stats(rows: list[dict]) -> dict:
    """Median gaps of a group, the spread of the dry level and the representative program."""
    out: dict = {"programs": len(rows)}
    for side in SIDES:
        out[side] = {
            m: round(statistics.median(float(r[f"{side}_{m}"]) for r in rows), 1) for m in METRICS
        }
    levels = [float(r["dry_level"]) for r in rows]
    q = quartiles(levels)
    out["dry_level_p25_p75"] = [round(q[0], 1), round(q[2], 1)]
    out["dry_level_abs_median"] = round(statistics.median(abs(v) for v in levels), 1)
    rep = representative(rows)
    out["representative"] = {
        "entry": rep["entry"],
        **{f"dry_{m}": float(rep[f"dry_{m}"]) for m in METRICS},
    }
    return out


def groups(rows: list[dict], key: str) -> dict:
    """`group_stats` of the clean rows per value of `key`, largest group first."""
    by: dict[str, list[dict]] = {}
    for r in filter(clean, rows):
        by.setdefault(r[key], []).append(r)
    ordered = sorted(by.items(), key=lambda kv: (-len(kv[1]), kv[0]))
    return {name: group_stats(members) for name, members in ordered}


def summary(rows: list[dict]) -> dict:
    status: dict[str, int] = {}
    for r in rows:
        status[r["status"]] = status.get(r["status"], 0) + 1
    used = [r for r in rows if clean(r)]
    out = {
        "anchor_db": ANCHOR_DB,
        "programs": len(rows),
        "status": dict(sorted(status.items())),
        "synth_only_compared": len(used),
    }
    if used:
        out["all"] = group_stats(used)
        out["by_filter"] = groups(rows, "filter")
        out["by_osc"] = groups(rows, "osc")
        out["by_unison"] = groups(rows, "unison")
    return out


def markdown(table: dict, title: str) -> list[str]:
    """Dry gaps of one `groups` result as a markdown table."""
    lines = [
        f"| {title} | programs | level | p25 to p75 | colour | low | mid | high | air | width |"
        " representative (level, colour) |",
        "|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---|",
    ]
    for name, g in table.items():
        d, rep = g["dry"], g["representative"]
        lo, hi = g["dry_level_p25_p75"]
        cells = [name, str(g["programs"]), f"{d['level']:.1f}", f"{lo:.1f} to {hi:.1f}"]
        cells += [f"{d[m]:.1f}" for m in ("colour", "low", "mid", "high", "air", "width")]
        entry = Path(rep["entry"]).stem
        cells.append(f"{entry} ({rep['dry_level']:.1f}, {rep['dry_colour']:.1f})")
        lines.append("| " + " | ".join(cells) + " |")
    return lines


def load_rows(work: Path, census: Path) -> list[dict]:
    """One row per indexed program with a synth layer."""
    with census.open(newline="") as f:
        by_slug = {r["slug"]: r for r in csv.DictReader(f)}
    rows = []
    for line in (work / "index.jsonl").read_text().splitlines():
        index = json.loads(line) if line.strip() else {}
        if "synth" not in index.get("engines", []):
            continue
        rows.append(program_row(index, by_slug[index["slug"]]))
    return sorted(rows, key=lambda r: r["entry"])


def merge_json(path: Path, block: dict) -> None:
    """Sets `synth_full_sound` in the census JSON and keeps everything else."""
    doc = json.loads(path.read_text())
    doc["synth_full_sound"] = block
    path.write_text(json.dumps(doc, indent=1) + "\n")


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--census", type=Path, required=True, help="lle_census_metrics measure CSV")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    ap.add_argument("--checked", required=True)
    ap.add_argument("--base", required=True)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    rows = load_rows(ns.work, ns.census)
    ns.out.parent.mkdir(parents=True, exist_ok=True)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    block = {"checked": ns.checked, "base": ns.base, **summary(rows)}
    merge_json(ns.json, block)
    for key, title in (("by_filter", "filter"), ("by_osc", "oscillator"), ("by_unison", "unison")):
        print("\n".join(markdown(block.get(key, {}), title)) + "\n")
    print(json.dumps({k: block[k] for k in ("programs", "status", "synth_only_compared")}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
