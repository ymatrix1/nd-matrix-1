#!/usr/bin/env python3
"""Level parity of one program, layer by layer, between the native core and the LLE.

`lle_layer_solo` writes the whole program, the organ, each synth layer and the piano alone, with the
native renders, in the work layout of `lle_full_census.py`. This tool runs the LLE on every part
with the census configuration (firmware routing and the Master Clock feed, the piano through the
SMP post stage; `run --piano-bus-tap` reads it at the layer bus instead) and prints
the levels of both sides.

    cargo build --release -p nord-tools --bin lle_layer_solo --bin lle_engine_run
    target/release/lle_layer_solo BK.ns4b "Program/Bank A/Boxxx.ns4p" W --ticks 72000 \
        --event 1500:on:43:100 --event 60000:off:43
    python tools/lle_layer_parity.py run --work W --lle-dir DIR --ticks 72000 --note 43 \
        --on 1500 --off 60000 --jobs 4
    python tools/lle_layer_parity.py report --work W --on 1500 --off 60000

`DIR` is the census image directory (`docs/research/native-vs-lle-full-sound.md` s6). `W` holds
vendor-derived audio: keep it out of the repository (D20, D128).
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_full_census as census
import numpy as np
from wav_stats import read_wav

# EMPIRICAL: median native minus LLE level of the dry factory programs on each oracle setup
# (`docs/research/native-vs-lle-full-sound.md` s2). The absolute scale of the LLE is unknown, so a
# part is at parity when its gap equals the offset of its setup. Note 60, one run per program.
# ASSUMED since D1768: a piano played through the post stage runs on the firmware routing and takes
# the `synth` offset; the `piano` one was measured on the bus tap, and no residual of the post
# stage setup has been measured.
OFFSET_DB = {"synth": 10.55, "piano": 8.5}
TICKS_PER_S = 24_000.0
#: ASSUMED: the held window starts 30 ms after note on, as in `lle_census_metrics`.
SKIP_S = 0.030
#: ASSUMED: envelope block for the arpeggiator step comparison.
BLOCK_S = 0.010
#: ASSUMED: largest step phase searched between the two clocks, in blocks: 130 ms, under half a
#: step of the fastest Boxxx arpeggiator (about 270 ms in these runs), so one shift fits.
MAX_LAG = 13


def setup_of(row: dict) -> str:
    """The oracle setup a part runs on (`lle_full_census.oracle_config`)."""
    return "piano" if census.tapped(row) else "synth"


def db(rms: float) -> float:
    return -math.inf if rms <= 0.0 else 20.0 * math.log10(rms)


def rms(x: np.ndarray) -> float:
    return float(np.sqrt(np.mean(np.square(x, dtype=np.float64)))) if x.size else 0.0


def held(x: np.ndarray, rate: float, on: int, off: int) -> np.ndarray:
    """Frames of `x` (channels, frames) from 30 ms after tick `on` to tick `off`."""
    first = round((on / TICKS_PER_S + SKIP_S) * rate)
    return x[..., first : round(off / TICKS_PER_S * rate)]


def envelope(x: np.ndarray, rate: float) -> np.ndarray:
    """RMS of both channels in consecutive 10 ms blocks."""
    n = round(BLOCK_S * rate)
    m = x.shape[-1] // n
    if m == 0:
        return np.zeros(0)
    blocks = x[..., : m * n].reshape(-1, m, n).astype(np.float64)
    return np.sqrt(np.mean(np.square(blocks), axis=(0, 2)))


def correlation(a: np.ndarray, b: np.ndarray) -> float | None:
    """Pearson correlation of two envelopes, `None` when one of them does not move."""
    n = min(len(a), len(b))
    if n < 2 or np.std(a[:n]) == 0.0 or np.std(b[:n]) == 0.0:
        return None
    return float(np.corrcoef(a[:n], b[:n])[0, 1])


def aligned(a: np.ndarray, b: np.ndarray) -> dict:
    """Best correlation of envelope `b` shifted against `a`, and the shift in milliseconds
    (positive: `b` is late)."""
    found = [
        (correlation(a[max(-k, 0) :], b[max(k, 0) :]), k) for k in range(-MAX_LAG, MAX_LAG + 1)
    ]
    scored = [(r, k) for r, k in found if r is not None]
    if not scored:
        return {"envelope_corr": None, "lag_ms": None}
    r, k = max(scored, key=lambda s: (s[0], -abs(s[1])))
    return {"envelope_corr": r, "lag_ms": round(k * BLOCK_S * 1000)}


def load(path: Path) -> tuple[np.ndarray, float]:
    frames, rate = read_wav(path.read_bytes())
    return frames.T.astype(np.float32), float(rate)


def power_sum(levels_db: list[float]) -> float:
    """Level of uncorrelated parts played together."""
    return db(math.sqrt(sum(10.0 ** (v / 10.0) for v in levels_db)))


def part_levels(native: Path, lle: Path, setup: str, on: int, off: int) -> dict:
    """Held level of both sides, the gap over the setup offset and the envelope correlation."""
    nat, rate = load(native)
    emu, emu_rate = load(lle)
    if rate != emu_rate:
        raise ValueError(f"{native}: {rate} Hz, {lle}: {emu_rate} Hz")
    a, b = held(nat, rate, on, off), held(emu, rate, on, off)
    native_db, lle_db = db(rms(a)), db(rms(b))
    return {
        "native_db": native_db,
        "lle_db": lle_db,
        "gap_db": native_db - lle_db,
        "residual_db": native_db - lle_db - OFFSET_DB[setup],
        **aligned(envelope(a, rate), envelope(b, rate)),
    }


def mix(parts: list[tuple[np.ndarray, str]]) -> np.ndarray:
    """LLE renders of different setups on the native scale: each gains its setup offset."""
    n = min(x.shape[-1] for x, _ in parts)
    return sum(x[..., :n] * 10.0 ** (OFFSET_DB[setup] / 20.0) for x, setup in parts)


def report(work: Path, on: int, off: int) -> dict:
    rows = {r["slug"].rsplit("__", 1)[1]: r for r in census.load_index(work)}
    out: dict = {"parts": {}}
    for tag, row in rows.items():
        setup = setup_of(row)
        for variant in ["wet", "dry"]:
            # the synth setup carries no piano: compare with the native render without it
            native = census.native_variant(row, variant)
            lle, _ = census.paths(work, row["slug"], variant)
            out["parts"][f"{tag}.{variant}"] = part_levels(
                work / "native" / f"{row['slug']}.{native}.wav", lle, setup, on, off
            )
    for variant in ["wet", "dry"]:
        # every solo part on the firmware routing; a tapped piano is another run setup
        layers = [
            out["parts"][f"{tag}.{variant}"]
            for tag, row in rows.items()
            if tag != "all" and setup_of(row) == "synth"
        ]
        if "all" in rows and layers:
            # how far the synth layers together are from the sum of the layers alone
            out[f"additivity.{variant}"] = {
                f"{side}_db": out["parts"][f"all.{variant}"][f"{side}_db"]
                - power_sum([v[f"{side}_db"] for v in layers])
                for side in ["native", "lle"]
            }
    if "all" in rows and "piano" in rows and census.tapped(rows["piano"]):
        for variant in ["wet", "dry"]:
            synth, rate = load(census.paths(work, rows["all"]["slug"], variant)[0])
            piano, _ = load(census.paths(work, rows["piano"]["slug"], variant)[0])
            nat, _ = load(work / "native" / f"{rows['all']['slug']}.{variant}.wav")
            a = held(nat, rate, on, off)
            b = held(mix([(synth, "synth"), (piano, "piano")]), rate, on, off)
            out[f"together.{variant}"] = {
                "native_db": db(rms(a)),
                "lle_db": db(rms(b)),
                "residual_db": db(rms(a)) - db(rms(b)),
                **aligned(envelope(a, rate), envelope(b, rate)),
            }
    return out


def cmd_run(ns: argparse.Namespace) -> int:
    work = ns.work.resolve()
    census.TICKS = ns.ticks
    script = [f"{ns.on}:on:{ns.note}:{ns.velocity}", f"{ns.off}:off:{ns.note}"]
    exe = (ns.bin / "lle_engine_run").resolve()
    stamp = census.oracle_stamp(ns.lle_dir, exe) + f"\n{ns.ticks} {script}"
    census.claim_work(work, stamp + " piano-bus-tap" if ns.piano_bus_tap else stamp)
    if ns.piano_bus_tap:
        census.mark_piano_bus_tap(work)
    jobs = [(row, v) for row in census.load_index(work) for v in ["wet", "dry"]]
    jobs = [(row, v) for row, v in jobs if not census.done(work, row["slug"], v)]
    with ThreadPoolExecutor(ns.jobs) as pool:
        results = pool.map(
            lambda j: (j, census.run_oracle(work, ns.lle_dir, exe, *j, script=script)), jobs
        )
        failed = 0
        for (row, variant), result in results:
            failed += result["rc"] != 0
            print(row["slug"], variant, result, flush=True)
    return 1 if failed else 0


def cmd_report(ns: argparse.Namespace) -> int:
    print(json.dumps(report(ns.work.resolve(), ns.on, ns.off), indent=1))
    return 0


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, func in [("run", cmd_run), ("report", cmd_report)]:
        p = sub.add_parser(name)
        p.add_argument("--work", type=Path, required=True)
        p.add_argument("--on", type=int, default=1500)
        p.add_argument("--off", type=int, default=60000)
        p.set_defaults(func=func)
        if name == "run":
            p.add_argument("--lle-dir", type=Path, required=True)
            p.add_argument("--bin", type=Path, default=Path("target/release"))
            p.add_argument("--ticks", type=int, default=72000)
            p.add_argument("--note", type=int, default=43)
            p.add_argument("--velocity", type=int, default=100)
            p.add_argument("--jobs", type=int, default=4)
            p.add_argument("--piano-bus-tap", action="store_true")
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    sys.exit(main())
