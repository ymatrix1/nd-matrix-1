#!/usr/bin/env python3
"""Native peak of every factory program with a short and a long hold (bean `ns4-vxq7`).

`chain-tap-census.md` held key 60 for 0.25 s and listed programs as silent or quiet. An
arpeggiator or a slow attack may not sound in that window, so this renders each program twice with
`ns4 render-patch` (default options) and reports both peaks and the onset.

    cargo build --release -p nord-core --bin ns4
    uv run python tools/quiet_programs.py --ns4 target/release/ns4 --backup BK.ns4b \\
        --programs factory_programs/Program --out docs/research/data/quiet-programs.csv

`--programs` holds the extracted `Bank */*.ns4p` files. Output is numbers and program names only.
"""

from __future__ import annotations

import argparse
import csv
import math
import struct
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RATE = 48_000
# The census renders (`chain-tap-census.md` s0) and a hold long enough for slow arpeggios.
HOLDS = {"short": (12_000, 24_000), "long": (192_000, 216_000)}
QUIET_DB = -35.0
ONSET_DB = -60.0
SILENT_DB = -240.0
FIELDS = ["entry", "short_peak_db", "long_peak_db", "long_onset_s", "class"]


def db(x: float) -> float:
    return 20.0 * math.log10(x) if x > 1e-12 else SILENT_DB


def float_frames(wav: bytes) -> list[float]:
    """Samples of the `data` chunk of a 32-bit float WAV."""
    at = 12
    while at + 8 <= len(wav):
        tag, size = wav[at : at + 4], struct.unpack_from("<I", wav, at + 4)[0]
        if tag == b"data":
            body = wav[at + 8 : at + 8 + size]
            return list(struct.unpack(f"<{len(body) // 4}f", body[: len(body) // 4 * 4]))
        at += 8 + size + (size & 1)
    raise ValueError("no data chunk")


def peak_db(samples: list[float]) -> float:
    return db(max((abs(s) for s in samples), default=0.0))


def onset_s(samples: list[float], channels: int = 2) -> float | None:
    """Time of the first sample above `ONSET_DB`."""
    limit = 10.0 ** (ONSET_DB / 20.0)
    return next((i // channels / RATE for i, s in enumerate(samples) if abs(s) > limit), None)


def classify(short: float, long: float) -> str:
    """Why a program was on the census list: `hold` (only the short window is quiet), `quiet`
    (quiet with the long hold too), `silent`, or `ok`."""
    if long <= SILENT_DB:
        return "silent"
    if long < QUIET_DB:
        return "quiet"
    return "hold" if short < QUIET_DB else "ok"


def render(ns4: Path, backup: Path, entry: str, hold: int, frames: int, wav: Path) -> list[float]:
    cmd = [str(ns4), "render-patch", entry, "--backup", str(backup), "--note", "60"]
    cmd += ["--velocity", "100", "--frames", str(frames), "--hold", str(hold), "--wav", str(wav)]
    subprocess.run(cmd, check=True, capture_output=True)  # noqa: S603
    return float_frames(wav.read_bytes())


def measure(ns4: Path, backup: Path, entry: str, tmp: Path) -> dict[str, str]:
    wav = tmp / (entry.replace("/", "_") + ".wav")
    peaks, onset = {}, None
    for name, (hold, frames) in HOLDS.items():
        samples = render(ns4, backup, entry, hold, frames, wav)
        peaks[name] = peak_db(samples)
        onset = onset_s(samples) if name == "long" else onset
    wav.unlink()
    return {
        "entry": entry,
        "short_peak_db": f"{peaks['short']:.1f}",
        "long_peak_db": f"{peaks['long']:.1f}",
        "long_onset_s": "" if onset is None else f"{onset:.3f}",
        "class": classify(peaks["short"], peaks["long"]),
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the factory bank
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--ns4", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--programs", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ns = ap.parse_args(argv)
    entries = sorted(f"Program/{p.parent.name}/{p.name}" for p in ns.programs.glob("*/*.ns4p"))
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(ns.jobs) as pool:
        rows = list(pool.map(lambda e: measure(ns.ns4, ns.backup, e, Path(tmp)), entries))
    with ns.out.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    for kind in ("ok", "hold", "quiet", "silent"):
        print(kind, sum(r["class"] == kind for r in rows))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
