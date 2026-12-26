#!/usr/bin/env python3
"""The one metric set of `score.py`: level, third-octave colour, tail and stereo width.

The definitions are those of `lle_census_audio` (the factory census), here with the sample rate and
the windows as arguments so that hardware recordings can be scored too. `rank` recomputes every
score from the gap columns, so merged shards are scored over the whole set, never per shard.
"""

from __future__ import annotations

import statistics

import lle_census_audio as au
import lle_census_metrics as cm
import numpy as np

#: ASSUMED (census thresholds): the gap of each metric that counts as one score unit (dB).
LIMITS = cm.LIMITS
#: Tier order of the report: the priority of the evidence.
TIERS = ("hw", "factory")


def band_powers(x: np.ndarray, rate: float) -> np.ndarray:
    """`lle_census_audio.band_powers` at any sample rate."""
    w = np.hanning(len(x))[:, None]
    spec = (np.abs(np.fft.rfft(x * w, axis=0)) ** 2).sum(axis=1)
    f = np.fft.rfftfreq(len(x), 1.0 / rate)
    edge = 2.0 ** (1.0 / 6.0)
    return np.array([spec[(f >= c / edge) & (f < c * edge)].sum() for c in au.CENTRES])


def measure(
    x: np.ndarray, rate: float, held: tuple[int, int], tail: tuple[int, int] | None
) -> dict:
    """`lle_census_audio.measure` of stereo frames `x` over `held` and `tail` (frame ranges);
    `tail` is None when the clip has no release to measure."""
    h = x[held[0] : held[1]]
    if len(h) == 0:
        raise ValueError(f"empty held window {held} of {len(x)} frames")
    power = float(np.mean(h**2))
    level = au.db(power)
    mid = float(np.mean(((h[:, 0] + h[:, 1]) / 2.0) ** 2))
    side = float(np.mean(((h[:, 0] - h[:, 1]) / 2.0) ** 2))
    bands = band_powers(h, rate)
    total = bands.sum()
    t = x[tail[0] : tail[1]] if tail else x[:0]
    return {
        "level": level,
        "tail": max(au.db(float(np.mean(t**2))) - level, au.TAIL_FLOOR_DB) if len(t) else None,
        "width": au.db(side / mid, au.WIDTH_FLOOR_DB) if mid > 0 else 0.0,
        "bands": np.array([au.db(p / total) if total > 0 else -200.0 for p in bands]),
    }


def gaps(candidate: dict, reference: dict, mono_reference: bool = False) -> dict:
    """Gaps of two `measure` results, candidate minus reference. A metric that cannot be read
    (no tail, or width against a mono recording) is None."""
    band, counted = au.band_gap(candidate, reference)
    tail = None
    if candidate["tail"] is not None and reference["tail"] is not None:
        tail = candidate["tail"] - reference["tail"]
    return {
        "level": candidate["level"] - reference["level"],
        "tail": tail,
        "width": None if mono_reference else candidate["width"] - reference["width"],
        **au.colour(band, counted),
    }


def score_of(values: dict[str, float | None]) -> tuple[float, str, float]:
    """Score (largest gap over its limit), the metric that sets it and the summed excess."""
    ratios = {m: abs(values[m]) / LIMITS[m] for m in LIMITS if values.get(m) is not None}
    if not ratios:
        return 0.0, "", 0.0
    worst = max(ratios, key=ratios.get)
    return ratios[worst], worst, sum(max(r - 1.0, 0.0) for r in ratios.values())


def rank_hw(rows: list[dict]) -> list[dict]:
    """Scores the hardware rows. The recording gain is unknown, so `level_rel` is the level gap
    minus the median level gap of the same side (`core` or `lle`)."""
    out = [dict(r) for r in rows]
    by: dict[str, list[float]] = {}
    for r in out:
        if r["status"] == "ok":
            by.setdefault(r["side"], []).append(r["gaps"]["level"])
    median = {k: statistics.median(v) for k, v in by.items()}
    for r in out:
        if r["status"] != "ok":
            continue
        rel = r["gaps"]["level"] - median[r["side"]]
        score, worst, excess = score_of(r["gaps"] | {"level": rel})
        r.update(level_rel=rel, score=score, worst=worst, excess=excess)
    out.sort(key=lambda r: (r["side"], -r.get("score", -1.0), r["id"]))
    return out


def rank_factory(rows: list[dict]) -> list[dict]:
    """`lle_census_metrics.rank` over all rows, plus the summed excess of each scored row."""
    out = cm.rank([dict(r) for r in rows])
    for r in out:
        if r["score"]:
            values = {m: float(r["level_rel"] if m == "level" else r[f"wet_{m}"]) for m in LIMITS}
            r["excess"] = score_of(values)[2]
    return out


def totals(rows: list[dict]) -> dict:
    """Headline numbers of one scored set."""
    scored = [r for r in rows if r.get("score") not in (None, "")]
    scores = [float(r["score"]) for r in scored]
    return {
        "rows": len(rows),
        "scored": len(scored),
        "median_score": round(statistics.median(scores), 3) if scores else None,
        "over_limit": sum(s > 1.0 for s in scores),
        "excess": round(sum(r["excess"] for r in scored), 1),
    }
