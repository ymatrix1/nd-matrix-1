#!/usr/bin/env python3
"""Shard files of `score.py`: merge them, recompute every score and write the report."""

from __future__ import annotations

import score_health as sh
import score_metrics as sm

SCHEMA = 1
TIER_KEYS = ("hw", "factory", "sweep")


def merge(shards: list[dict], partial: bool = False) -> dict:
    """One result from shard files. Refuses mixed builds, repeated shards and, unless `partial`,
    missing ones."""
    if not shards:
        raise ValueError("no shard files")
    if {s["schema"] for s in shards} != {SCHEMA}:
        raise ValueError("unknown shard schema")
    counts = {s["shard"][1] for s in shards}
    if len(counts) != 1:
        raise ValueError(f"shards of different splits: {sorted(counts)}")
    n = counts.pop()
    have = [s["shard"][0] for s in shards]
    if len(have) != len(set(have)):
        raise ValueError(f"repeated shard: {sorted(have)}")
    missing = sorted(set(range(1, n + 1)) - set(have))
    if missing and not partial:
        raise ValueError(f"missing shards {missing} of {n} (--partial to merge anyway)")
    tiers = {tuple(t for t in TIER_KEYS if t in s) for s in shards}
    if len(tiers) != 1 and not partial:
        raise ValueError(f"shards ran different tiers: {sorted(tiers)}")
    for tier in TIER_KEYS:
        for field in ("core_stamp", "oracle_stamp"):
            seen = {s["info"].get(tier, {}).get(field) for s in shards if tier in s}
            if len(seen) > 1:
                raise ValueError(f"shards differ in {tier} {field}: other builds or switches")
    out = {"schema": SCHEMA, "shard": [1, 1], "info": {}, "missing": missing}
    for tier in TIER_KEYS:
        parts = [s[tier] for s in shards if tier in s]
        if parts:
            out[tier] = [row for part in parts for row in part]
    for s in sorted(shards, key=lambda s: s["shard"][0]):
        out["info"].update({f"{t} {s['shard'][0]}/{n}": i for t, i in s["info"].items()})
        for name in ("clips", "sweep_baseline"):
            if name in s:
                out[name] = s[name]
    return out


def scored(result: dict) -> dict:
    """Ranked rows and headline numbers of every tier present, in priority order."""
    out = {}
    if "hw" in result:
        rows = sm.rank_hw(result["hw"])
        sides = {r["side"] for r in rows}
        out["hw"] = {
            "rows": rows,
            "totals": {s: sm.totals([r for r in rows if r["side"] == s]) for s in sorted(sides)},
        }
    if "factory" in result:
        rows = sm.rank_factory(result["factory"])
        out["factory"] = {"rows": rows, "totals": {"core": sm.totals(rows)}}
    if "sweep" in result:
        out["sweep"] = sh.sweep_report(result["sweep"], result.get("sweep_baseline"))
    if "clips" in result:
        out["clips"] = sh.clip_alarm(result["clips"]["now"], result["clips"]["before"])
    return out


def _totals_line(tier: str, side: str, t: dict) -> str:
    return (
        f"| {tier} | {side} | {t['scored']}/{t['rows']} | {t['median_score']} | "
        f"{t['over_limit']} | {t['excess']} |"
    )


def markdown(result: dict, report: dict, top: int = 10) -> str:
    """The printed report: hardware first, then factory, sweep and the clip alarm."""
    lines = [
        "| tier | side | scored | median score | over limit | excess |",
        "|---|---|---:|---:|---:|---:|",
    ]
    for tier in sm.TIERS:
        for side, t in report.get(tier, {}).get("totals", {}).items():
            lines.append(_totals_line(tier, side, t))
    if result.get("missing"):
        lines.append(f"\nPARTIAL: shards {result['missing']} are missing.")
    if "hw" in report:
        lines += [
            "",
            "Hardware pairs:",
            "",
            "| pair | side | score | worst | level | colour | tail | width |",
            "|---|---|---:|---|---:|---:|---:|---:|",
        ]
        for r in report["hw"]["rows"]:
            if r["status"] != "ok":
                lines.append(f"| {r['id']} | {r['side']} | {r['status']} | | | | | |")
                continue
            g = r["gaps"] | {"level": r["level_rel"]}
            cells = ["" if g[m] is None else f"{g[m]:.1f}" for m in ("level", "colour")]
            cells += ["" if g[m] is None else f"{g[m]:.1f}" for m in ("tail", "width")]
            head = f"| {r['id']} | {r['side']} | {r['score']:.2f} | {r['worst']} | "
            lines.append(head + " | ".join(cells) + " |")
    if "factory" in report:
        lines += [
            "",
            f"Factory, worst {top} (core against LLE):",
            "",
            "| program | score | group | cause | level | colour | tail | width |",
            "|---|---:|---|---|---:|---:|---:|---:|",
        ]
        for r in report["factory"]["rows"][:top]:
            keys = ("slug", "score", "group", "cause", "level_rel", "wet_colour", "wet_tail")
            cells = [str(r[k]) for k in (*keys, "wet_width")]
            lines.append("| " + " | ".join(cells) + " |")
    if "sweep" in report:
        s = report["sweep"]
        problems = ", ".join(f"{k} {v}" for k, v in s["problems"].items())
        lines += ["", f"Sweep: {s['programs']} programs: {problems}."]
        if "moved" in s:
            lines.append(
                f"Against the baseline ({s['compared']} programs): {len(s['moved'])} moved over "
                f"{sh.MOVE_DB} dB, {len(s['newly_silent'])} newly silent."
            )
            lines += [f"- {name}: {db:+.2f} dB" for name, db in s["moved"][:top]]
    if "clips" in report:
        c = report["clips"]
        word = "ALARM" if c["worse"] else "quiet"
        lines += ["", f"Clips (alarm only): {word}, {c['compared']} compared."]
        lines += [f"- {name}: {a:.2f} to {b:.2f}" for name, a, b in c["worse"]]
        if c["missing"]:
            lines.append(f"Not rendered: {', '.join(c['missing'])}.")
    if result.get("info"):
        lines += ["", "Run:"]
        for tier, info in result["info"].items():
            shown = {k: v for k, v in info.items() if not k.endswith("_stamp")}
            lines.append(f"- {tier}: {shown}")
    return "\n".join(lines) + "\n"
