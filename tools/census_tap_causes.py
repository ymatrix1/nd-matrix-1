#!/usr/bin/env python3
"""Cause per program of the chain tap census, and the host-scale test of every ring tap (ns4-7d2q).

Inputs (all local, none committed): the chain census of `program_rank_chain.py`
(`chain.jsonl`), `program_expect.py` lines, the native renders of `census_tap_gap.py`
(`--wav-dir`), optionally longer native renders of the arp programs (`--arp-wav-dir`, the chain
holds them 15,000 ticks) and the full-sound census CSV (`--full-census`, its `dry_level` is the
effects-off LLE host buffer against the native engine).

A tap is **host scale** when its gap to the native held level has a standard deviation under
6 dB and the two levels correlate at 0.7 or more (the bounds of `host-scale-taps.md`, ASSUMED).

    python tools/census_tap_causes.py --chain chain.jsonl --expect expect.jsonl --wav-dir wav \
        --previous chain-tap-census.csv \
        --arp-wav-dir wav_arp --full-census census.csv --csv causes.csv

Provenance: EMPIRICAL (measurement script; thresholds are conventions of this tool).
"""

from __future__ import annotations

import argparse
import csv
import math
import statistics
import sys
from pathlib import Path

import census_tap_gap as tg

#: Host-scale bounds (`docs/research/host-scale-taps.md` s1). ASSUMED conventions.
MAX_SD_DB = 6.0
MIN_CORR = 0.7
#: Cause 7: native whole-render peak below this (dBFS) is "very quiet" (chain-tap-census s3).
#: ASSUMED convention of the census.
QUIET_DB = -35.0
#: Cause 9: a PNO core 2 window peak above this (dBFS, lane word) is the wavetable word scale.
#: ASSUMED: it separates the +8 to +15 dBFS group of chain-tap-census s3 from the other programs.
WAVETABLE_DB = 8.0
#: A quiet program within this of the median full-sound gap is quiet on the firmware too. ASSUMED:
#: the level limit of the full-sound census (`native-vs-lle-full-sound.md` s2).
LEVEL_LIMIT_DB = 3.0

#: The causes of `chain-tap-census.md` s3, by number.
CAUSES = {
    1: "PNO2 voice window: before the layer gain and FX",
    2: "SY ring: stand-in sample, no program level",
    3: "SMP ring: layer A before the chain",
    4: "piano program ranked by another engine's tap",
    5: "two piano layers: the ring taps layer A only",
    6: "arpeggiator: steps after the 0.25 s native hold",
    7: "native very quiet",
    8: "organ lane far from the median",
    9: "wavetable word scale at the PNO2 window",
    10: "SY ring silent: no voice in the hold",
}


def causes_of(row: dict, ex: dict) -> list[int]:
    """Census causes that apply to one `census_tap_gap` row (`ex`: its expectation line)."""
    tap, engines = row["tap"], row["engines"].split("+")
    layers = ex.get("layers", {})
    silent = row["tap_db"] is None or row["tap_db"] < tg.SILENT_DB
    hits = {
        1: tap == "pno2",
        2: tap == "sy" and not silent,
        3: tap == "smp",
        4: "piano" in engines and tap not in (None, "smp"),
        5: "piano_a" in layers and "piano_b" in layers,
        6: row["arp"],
        7: row["native_peak_db"] < QUIET_DB,
        8: tap == "pno1" and row["resid_db"] is not None and abs(row["resid_db"]) > tg.FAR_DB,
        9: tap == "pno2" and not silent and row["tap_db"] - tg.DAC_DB > WAVETABLE_DB,
        10: "sample" in engines and tap == "sy" and silent,
    }
    return [n for n, hit in hits.items() if hit]


def pearson(pairs: list[tuple[float, float]]) -> float | None:
    """Correlation of `(tap, native)` levels in dB, `None` when it is not defined."""
    if len(pairs) < 3:
        return None
    a, b = zip(*pairs, strict=True)
    if statistics.pstdev(a) == 0.0 or statistics.pstdev(b) == 0.0:
        return None
    return statistics.correlation(a, b)


def summarize(name: str, pairs: list[tuple[float, float]]) -> dict:
    """Host-scale numbers of one tap from `(tap dB, native dB)` pairs."""
    gaps = [t - n for t, n in pairs]
    corr = pearson(pairs)
    sd = statistics.pstdev(gaps) if len(gaps) > 1 else None
    return {
        "tap": name,
        "n": len(pairs),
        "median_gap_db": statistics.median(gaps) if gaps else None,
        "sd_db": sd,
        "corr": corr,
        "host_scale": sd is not None and corr is not None and sd < MAX_SD_DB and corr >= MIN_CORR,
    }


def ring_pairs(rows: list[dict]) -> dict[str, list[tuple[float, float]]]:
    """Per ring tap kind, `(tap, native held peak)` of the programs where both sound."""
    out: dict[str, list[tuple[float, float]]] = {}
    for r in rows:
        if r["gap_db"] is not None:
            out.setdefault(r["tap"], []).append((r["tap_db"], r["native_held_peak_db"]))
    return out


def record_of(line: dict) -> dict:
    """Chain record of one line of an earlier `census_tap_gap.py` CSV: only its selected tap, as
    `census_tap_gap.taps_of` reads it back to the same level."""
    tap, level = line["tap"], line["tap_db"]
    rec: dict = {"entry": line["entry"], "census": {"chips": {}}}
    if "sample" in line["engines"].split("+"):
        rec["audio"] = {"sy": {}}
    if not tap:
        return rec
    linear = 10.0 ** ((float(level) - (tg.DAC_DB if tap != "smp" else 0.0)) / 20.0)
    if tap in ("pno1", "pno2"):
        rec["census"]["chips"][tap.upper()] = {"peak": linear}
    elif tap == "smp":
        rec["census"]["smp"] = {"peak_dbfs": float(level)}
    else:
        rec["audio"] = {"sy": {"peak": linear}}
    return rec


def chain_records(chain: list[dict], previous: list[dict]) -> tuple[list[dict], int]:
    """The records of this run, completed with the earlier census for the programs it did not run;
    and how many of this run's ring taps are lost or differ by more than 0.1 dB from the earlier
    ones."""
    ran = {r["entry"]: r for r in chain}
    old = {line["entry"]: line for line in previous}
    moved = 0
    for entry, rec in ran.items():
        line = old.get(entry)
        if line and line["tap"]:
            taps = tg.taps_of(rec)
            lost = line["tap"] not in taps
            moved += lost or abs(taps[line["tap"]] - float(line["tap_db"])) > 0.1
    out = [ran.get(e) or record_of(line) for e, line in old.items()]
    out += [r for e, r in ran.items() if e not in old]
    return out, moved


def merge_arp(rows: list[dict], arp_rows: list[dict]) -> list[dict]:
    """`rows` with every arp program taken from `arp_rows`; residuals and flags computed again."""
    longer = {r["entry"]: r for r in arp_rows if r["arp"]}
    out = [dict(longer.get(r["entry"], r)) for r in rows]
    for r in out:
        r["flags"] = [f for f in r["flags"] if f != "far"]
        r.pop("resid_db", None)
        r.pop("kind_median_db", None)
    tg.add_residuals(out)
    out.sort(key=tg.rank_key)
    return out


def census_slug(entry: str) -> str:
    """The `slug` column of the full-sound census, as `full_census::slug` of `nord-tools`
    builds it: `Program/Bank D/Vox Inna-Gadda.ns4p` -> `Bank_D__Vox_Inna_Gadda`."""
    path = Path(entry)
    out = ""
    for c in f"{path.parent.name}__{path.stem}":
        if c.isascii() and c.isalnum():
            out += c
        elif c == "_" or not out.endswith("_"):
            out += "_"
    return out.strip("_")


def full_gaps(path: Path) -> dict[str, float]:
    """Slug to effects-off level gap (native minus LLE) of a full-sound census CSV, with the
    median of its oracle setup removed."""
    with path.open(newline="", encoding="utf-8") as fh:
        rows = [r for r in csv.DictReader(fh) if r["status"] == "ok" and r["dry_level"]]
    median = {
        c: statistics.median(float(r["dry_level"]) for r in rows if r["config"] == c)
        for c in {r["config"] for r in rows}
    }
    return {r["slug"]: float(r["dry_level"]) - median[r["config"]] for r in rows}


def quiet_verdict(gap: float | None) -> str:
    """What the full-sound census says about a very quiet native program."""
    if gap is None:
        return "no oracle level"
    if abs(gap) <= LEVEL_LIMIT_DB:
        return "quiet on the firmware too"
    return "native quieter than the firmware" if gap < 0 else "native louder than the firmware"


def table(summaries: list[dict]) -> str:
    """Markdown table of the host-scale test."""

    def f(v: float | None, digits: int = 1) -> str:
        return "n/a" if v is None or not math.isfinite(v) else f"{v:.{digits}f}"

    out = [
        "| Tap | n | Median gap dB | SD dB | Corr | Host scale |",
        "|---|---:|---:|---:|---:|---|",
    ]
    out += [
        f"| {s['tap']} | {s['n']} | {f(s['median_gap_db'])} | {f(s['sd_db'])} | "
        f"{f(s['corr'], 2)} | {'yes' if s['host_scale'] else 'no'} |"
        for s in summaries
    ]
    return "\n".join(out)


def program_rows(rows: list[dict], expect: dict[str, dict], full: dict[str, float]) -> list[dict]:
    """One CSV line per program: levels, flags, causes and, for quiet ones, the oracle verdict."""
    out = []
    for r in rows:
        causes = causes_of(r, expect.get(r["entry"], {}))
        gap = full.get(census_slug(r["entry"]))
        out.append(
            {
                "entry": r["entry"],
                "engines": r["engines"],
                "tap": r["tap"] or "",
                "tap_db": r["tap_db"],
                "native_peak_db": r["native_peak_db"],
                "native_held_peak_db": r["native_held_peak_db"],
                "gap_db": r["gap_db"],
                "resid_db": r["resid_db"],
                "full_census_dry_gap_db": gap,
                "flags": " ".join(r["flags"]),
                "causes": " ".join(map(str, causes)),
                "quiet": quiet_verdict(gap) if 7 in causes else "",
            }
        )
    return out


def cell(value: object) -> object:
    """CSV cell: numbers with one decimal."""
    if isinstance(value, float):
        return f"{value:.1f}"
    return "" if value is None else value


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--chain", type=Path, required=True)
    ap.add_argument("--previous", type=Path, help="earlier census_tap_gap CSV for the other taps")
    ap.add_argument("--expect", type=Path, required=True)
    ap.add_argument("--wav-dir", type=Path, required=True)
    ap.add_argument("--arp-wav-dir", type=Path, help="longer native renders of the arp programs")
    ap.add_argument("--full-census", type=Path, help="full-sound census CSV (dry_level)")
    ap.add_argument("--csv", type=Path)
    ns = ap.parse_args(argv)
    previous = []
    if ns.previous:
        with ns.previous.open(newline="", encoding="utf-8") as fh:
            previous = list(csv.DictReader(fh))
    ran = tg.load_jsonl(ns.chain)
    chain, moved = chain_records(ran, previous)
    if previous:
        print(f"ring taps: {len(ran)} run, {moved} lost or over 0.1 dB from --previous")
    expect = {r["entry"]: r for r in tg.load_jsonl(ns.expect)}
    rows = tg.build(chain, expect, ns.wav_dir)
    if ns.arp_wav_dir:
        rows = merge_arp(rows, tg.build(chain, expect, ns.arp_wav_dir))
    pairs = ring_pairs(rows)
    print(table([summarize(k, v) for k, v in sorted(pairs.items())]))
    lines = program_rows(rows, expect, full_gaps(ns.full_census) if ns.full_census else {})
    if ns.csv and lines:
        with ns.csv.open("w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(fh, list(lines[0]), lineterminator="\n")
            w.writeheader()
            w.writerows({k: cell(v) for k, v in line.items()} for line in lines)
    counts = {n: sum(str(n) in line["causes"].split() for line in lines) for n in CAUSES}
    print("\n".join(f"cause {n}: {counts[n]} ({CAUSES[n]})" for n in CAUSES))
    bare = [x["entry"] for x in lines if x["flags"] and not x["causes"]]
    print(f"programs: {len(lines)}; flagged without a cause: {len(bare)} {bare}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
