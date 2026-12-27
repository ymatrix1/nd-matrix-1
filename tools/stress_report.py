#!/usr/bin/env python3
"""Ranks the JSON lines of `stress_sweep` (crates/nord-tools/src/bin/stress_sweep.rs).

Usage: python tools/stress_report.py <shard.jsonl>... [--top N]

Prints markdown tables, the most audible problem first. Thresholds are tool conventions
(ASSUMED), the same for every program.
"""

from __future__ import annotations

import argparse
import json

# A block size difference below this is under the noise of a 24 bit converter.
BLOCK_FLOOR_DB = -100.0
# Rate differences worth a row.
RATE_LEVEL_DB = 3.0
RATE_BAND_DB = 6.0
# A band quieter than this is not worth a row (dBFS).
RATE_AUDIBLE_DBFS = -50.0
# A step at the program change this much above the steps before it is a click.
CLICK_STEP = 0.1
CLICK_RATIO = 3.0
# Share of frames held by the output limiter worth a row.
LIMITED_SHARE = 0.01


def load(paths: list[str]) -> list[dict]:
    rows = []
    for path in paths:
        with open(path, encoding="utf-8") as fh:
            rows += [json.loads(line) for line in fh if line.strip()]
    return sorted(rows, key=lambda r: r["entry"])


def takes(row: dict):
    """(rate, block, take) of one program line."""
    for rate, entry in row["rates"].items():
        for block, take in entry["blocks"].items():
            yield rate, block, take


def short(entry: str) -> str:
    return entry.removeprefix("Program/").removesuffix(".ns4p")


def findings(rows: list[dict]) -> dict[str, list[tuple]]:
    """Each check as rows of (sort key, cells), worst first."""
    out: dict[str, list[tuple]] = {
        k: []
        for k in (
            "panic",
            "non_finite",
            "stuck",
            "block",
            "sustain",
            "limiter",
            "click",
            "rate",
            "alloc",
            "load",
        )
    }
    for row in rows:
        name = short(row["entry"])
        worst: dict[str, tuple] = {}

        def keep(kind: str, key: float, *cells, name=name, worst=worst) -> None:
            if kind not in worst or key > worst[kind][0]:
                worst[kind] = (key, (name, *cells))

        for rate, block, t in takes(row):
            if "panic" in t:
                keep("panic", 1.0, rate, block, t["panic"], t.get("at", ""))
                continue
            h = t["health"]
            if h["non_finite"]:
                keep("non_finite", h["non_finite"], rate, block, h["non_finite"])
            if t["stuck_synth"]:
                keep("stuck", t["stuck_synth"], rate, block, t["stuck_synth"])
            diff = t.get("block_diff")
            if diff and diff["peak_db"] > BLOCK_FLOOR_DB:
                keep(
                    "block",
                    diff["rel_db"],
                    rate,
                    block,
                    f"{diff['peak_db']:.1f}",
                    f"{diff['rel_db']:.1f}",
                    diff["first_frame"],
                )
            if t["sustains"]:
                keep(
                    "sustain", h["tail_db"], rate, f"{h['tail_db']:.1f}", f"{h['tail_prev_db']:.1f}"
                )
            if h["limited_share"] > LIMITED_SHARE:
                keep("limiter", h["limited_share"], rate, f"{100 * h['limited_share']:.1f}")
            step, before = h.get("change_step", 0.0), h.get("before_step", 0.0)
            if step > CLICK_STEP and step > CLICK_RATIO * before:
                keep("click", step, rate, f"{step:.2f}", f"{before:.2f}")
            allocs = t["audio_allocs"] + t["change_allocs"]
            if allocs:
                keep("alloc", allocs, rate, block, t["audio_allocs"], t["change_allocs"])
            keep(
                "load",
                t["p999_load"],
                rate,
                block,
                f"{t['p999_load']:.2f}",
                f"{t['worst_load']:.2f}",
            )
        for rate, entry in row["rates"].items():
            d = entry.get("rate_diff")
            if not d:
                continue
            band = d["band_db"] if d.get("band_dbfs", 0.0) > RATE_AUDIBLE_DBFS else 0.0
            if d["level_db"] > RATE_LEVEL_DB or band > RATE_BAND_DB:
                keep(
                    "rate",
                    max(d["level_db"] / RATE_LEVEL_DB, band / RATE_BAND_DB),
                    rate,
                    f"{d['level_db']:.1f} (s {d['level_at_s']})",
                    f"{d['band_db']:.1f} (band {d['band']}, {d.get('band_dbfs', 0.0):.0f} dBFS)",
                )
        for kind, item in worst.items():
            out[kind].append(item)
    for items in out.values():
        items.sort(key=lambda i: (-i[0], i[1][0]))
    return out


HEADERS = {
    "panic": ("Program", "Rate", "Block", "Panic", "At"),
    "non_finite": ("Program", "Rate", "Block", "Samples"),
    "stuck": ("Program", "Rate", "Block", "Voices still gated"),
    "block": ("Program", "Rate", "Block", "Peak diff dB", "Diff / signal dB", "First frame"),
    "sustain": ("Program", "Rate", "Last second dB", "Second before dB"),
    "limiter": ("Program", "Rate", "Frames limited %"),
    "click": ("Program", "Rate", "Step at change", "Steps before"),
    "rate": ("Program", "Rate", "Level diff dB", "Band diff dB"),
    "alloc": ("Program", "Rate", "Block", "Audio calls", "Program change"),
    "load": ("Program", "Rate", "Block", "p99.9 load", "Worst load"),
}


def table(kind: str, items: list[tuple], top: int) -> str:
    head = HEADERS[kind]
    lines = [f"## {kind}: {len(items)} programs", ""]
    if items:
        lines += ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
        lines += ["| " + " | ".join(str(c) for c in cells) + " |" for _, cells in items[:top]]
        lines.append("")
    return "\n".join(lines)


def report(rows: list[dict], top: int) -> str:
    found = findings(rows)
    return "\n".join([f"# {len(rows)} programs", ""] + [table(k, v, top) for k, v in found.items()])


def main(argv: list[str] | None = None) -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("paths", nargs="+")
    p.add_argument("--top", type=int, default=20)
    args = p.parse_args(argv)
    print(report(load(args.paths), args.top))


if __name__ == "__main__":
    main()
