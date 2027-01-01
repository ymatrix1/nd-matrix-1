"""Per-program gaps of a `lle_piano_release.py` run, and every figure read from them.

The data file holds derived numbers only: per program and variant, the mean absolute gap to the
LLE's release curve in dB, one per span (no audio, curve or firmware content). Every count and
median of `docs/research/piano-release-slew-lle.md` comes from it, without firmware:

    python tools/lle_piano_release_gaps.py docs/research/data/piano-release-slew-lle.json

and it is written from a run's `--json` output with:

    python tools/lle_piano_release_gaps.py release.json --write data.json

Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import json
import statistics
from pathlib import Path

import numpy as np

#: Spans of the release curve compared with the LLE, ms after the note off.
SPANS = {"0_180ms": (0, 180), "100_300ms": (100, 300), "300_600ms": (300, 600)}
#: Level under the held level below which the curves are not told apart.
CURVE_FLOOR_DB = -60.0
#: Change of the mean gap that counts as closer or further.
MOVED_DB = 1.0
#: Variants compared with something other than the default: `(base, variant)`, the effect of the
#: key-up rate word on top of each release switch.
PAIRS = (("release_time", "keyup_rate_time"), ("shaped", "keyup_rate_shaped"))

Table = dict[str, dict[str, dict[str, float]]]


def curve_gap(a: list[float], b: list[float], span: tuple[int, int]) -> float:
    """Mean absolute gap of two release curves over `span` (ms), floored at `CURVE_FLOOR_DB`."""
    lo, hi = span[0] // 10, span[1] // 10
    x, y = (np.maximum(np.asarray(c[lo:hi]), CURVE_FLOOR_DB) for c in (a, b))
    return float(np.mean(np.abs(x - y)))


def gap_table(rows: list[dict], sides: list[str]) -> Table:
    """`program -> variant -> span -> gap` of the rows that have every curve."""
    return {
        r["program"]: {
            side: {
                name: round(curve_gap(r["curves"][side], r["lle_curve"], span), 3)
                for name, span in SPANS.items()
            }
            for side in sides
        }
        for r in rows
        if r.get("lle_curve") and all(r["curves"].get(s) for s in sides)
    }


def moved(table: Table, base: str, side: str, span: str) -> dict:
    """Median and mean gap of `base` and `side` over one span, and the programs `side` moves
    closer or further than `base` by more than `MOVED_DB`."""
    a = [p[base][span] for p in table.values()]
    b = [p[side][span] for p in table.values()]
    d = [y - x for x, y in zip(a, b, strict=True)]
    return {
        "base_median": round(statistics.median(a), 2),
        "base_mean": round(statistics.mean(a), 2),
        "median": round(statistics.median(b), 2),
        "mean": round(statistics.mean(b), 2),
        "closer": sum(v < -MOVED_DB for v in d),
        "further": sum(v > MOVED_DB for v in d),
        "n": len(d),
    }


def further_programs(table: Table, base: str, side: str) -> list[dict]:
    """The programs `side` moves further than `base` in at least one span (the union over the
    spans), each with its worst span; largest first."""
    out = []
    for program, sides in table.items():
        span = max(SPANS, key=lambda s: sides[side][s] - sides[base][s])
        if sides[side][span] - sides[base][span] > MOVED_DB:
            out.append(
                {
                    "program": program,
                    "span": span,
                    "base": sides[base][span],
                    "gap": sides[side][span],
                }
            )
    return sorted(out, key=lambda r: (r["base"] - r["gap"], r["program"]))


def report(table: Table) -> dict:
    """Every variant against the default, then the `PAIRS`: per span figures and the union."""
    if not table:
        return {}
    sides = next(iter(table.values()))
    pairs = [("default", s) for s in sides if s != "default"]
    pairs += [(a, b) for a, b in PAIRS if a in sides and b in sides]
    return {
        f"{base} -> {side}": {
            "spans": {name: moved(table, base, side, name) for name in SPANS},
            "further": further_programs(table, base, side),
        }
        for base, side in pairs
    }


def pack(table: Table) -> dict:
    """The committed form: one list of gaps per variant, in the order of `spans`."""
    return {
        "spans": list(SPANS),
        "programs": {
            program: {side: [gaps[s] for s in SPANS] for side, gaps in sides.items()}
            for program, sides in sorted(table.items())
        },
    }


def unpack(data: dict) -> Table:
    return {
        program: {side: dict(zip(data["spans"], gaps, strict=True)) for side, gaps in sides.items()}
        for program, sides in data["programs"].items()
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("input", type=Path, help="data file, or a run's --json output with --write")
    ap.add_argument("--write", type=Path, help="write the data file of a run's --json output")
    a = ap.parse_args(argv)
    data = json.loads(a.input.read_text())
    if a.write:
        rows = data["rows"]
        table = gap_table(rows, list(rows[0]["curves"]))
        lines = pack(table)
        # one program per line, so that a re-measure diffs by program
        body = ",\n".join(
            f"  {json.dumps(k)}: {json.dumps(v, separators=(',', ':'))}"
            for k, v in lines["programs"].items()
        )
        a.write.write_text(
            f'{{\n "spans": {json.dumps(lines["spans"])},\n "programs": {{\n{body}\n }}\n}}\n'
        )
        return 0
    print(json.dumps(report(unpack(data)), indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
