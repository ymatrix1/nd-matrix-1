#!/usr/bin/env python3
"""The release after note off of census renders: the oracle's dry WAV against any number of native
renders of the same programs (`docs/research/organ-release-tail.md`).

    lle_release_env.py WORK LABEL=DIR ...

`WORK` is a `lle_full_census.py run` work directory, each `DIR` a `lle_census_native` output
directory rendered with the same note script. It prints, per program, the census tail (level from
20 ms after note off to the end, dB under the held level) and the level of each window after note
off, then the median tail gap (native minus oracle) per label. A program with a silent held note on
either side is left out of that median and counted.
"""

from __future__ import annotations

import argparse
import statistics
from pathlib import Path

import lle_census_audio as au
import lle_full_census as fc
import numpy as np

#: EMPIRICAL: a reporting choice, not a hardware constant.
WINDOW_S = 0.005


def windows(x: np.ndarray, count: int) -> list[float]:
    """Level of `count` windows after note off, in dB under the level of the last 100 ms held."""
    off = au.frame_of_tick(fc.NOTE_OFF)
    step = round(WINDOW_S * au.RATE)
    held = float(np.mean(x[off - round(0.1 * au.RATE) : off] ** 2))
    if held <= 0.0 or len(x) < off + count * step:
        raise ValueError("render silent at the note off or too short")
    return [
        au.db(float(np.mean(x[off + k * step : off + (k + 1) * step] ** 2)) / held, -99.0)
        for k in range(count)
    ]


def report(work: Path, natives: list[tuple[str, Path]], count: int) -> list[str]:
    out: list[str] = []
    gaps: dict[str, list[float]] = {label: [] for label, _ in natives}
    muted = {label: 0 for label, _ in natives}
    for row in fc.load_index(work):
        slug = row.get("slug", "")
        source = "wet" if "error" not in row and fc.has_no_effects(row) else "dry"
        if "error" in row or not fc.done(work, slug, source):
            continue
        name = f"{slug}.{fc.native_variant(row, 'dry')}.wav"
        oracle = au.read_wav(fc.paths(work, slug, source)[0])
        sides = [("oracle", oracle)]
        sides += [(label, au.read_wav(d / "native" / name)) for label, d in natives]
        out.append(slug)
        ref = au.measure(oracle)
        for label, x in sides:
            m = au.measure(x)
            own = m["tail"]
            if label != "oracle":
                # two silent renders have a tail of 0 dB each, which is not a match
                if au.silent(ref) or au.silent(m):
                    muted[label] += 1
                else:
                    gaps[label].append(own - ref["tail"])
            try:
                levels = " ".join(f"{v:4.0f}" for v in windows(x, count))
            except ValueError as e:
                levels = str(e)
            out.append(f"  {label:12} tail {own:6.1f} | {levels}")
    for label, g in gaps.items():
        left = f", {muted[label]} silent left out" if muted[label] else ""
        if g:
            out.append(
                f"{label}: tail gap median {statistics.median(g):+.1f} dB over {len(g)} programs, "
                f"{sum(abs(v) <= 10.0 for v in g)} within 10 dB{left}"
            )
        elif muted[label]:
            out.append(f"{label}: no tail gap{left}")
    return out


def labelled(text: str) -> tuple[str, Path]:
    label, sep, path = text.partition("=")
    if not sep or not label or not path:
        raise argparse.ArgumentTypeError(f"expected LABEL=DIR, got {text!r}")
    return label, Path(path)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("work", type=Path)
    p.add_argument("native", type=labelled, nargs="+")
    p.add_argument("--windows", type=int, default=20)
    ns = p.parse_args(argv)
    print("\n".join(report(ns.work, ns.native, ns.windows)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
