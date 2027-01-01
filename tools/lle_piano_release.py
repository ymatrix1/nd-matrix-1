"""Piano note-off in the LLE against the native engine, program by program (bean `ns4-fsp1`).

The census note with a tail of about 1 s after the note off. The LLE is `lle_engine_run` with the
piano sound bound, through the SMP post stage (D1768; the runs recorded before it used the bus tap,
a unity stand-in). Release and onset are levels relative to each side's own held level; the held
level itself is compared after removing the median gap of the run (the LLE host scale is unknown).

`--mixed` keeps every entry with a piano, also those with organ, synth or sample layers or a
second piano (the LLE binds one piano sound, so a second one is missing on that side).

`--hold-ticks N` holds the note N ticks instead and measures the level along it (`decay_curve`,
`HOLD_SETS`): the switches that change a held note rather than its release.

Variants are the native release switches (`SETS`); `summary.compare` counts the programs each moves
closer to or further from the LLE than the default, by more than `MOVED_DB`. The shaped release
reads its tables from the user's OS update file: name it in `NS4_WAVE_TABLES`.

    python tools/lle_piano_release.py --bin target/release --lle-dir DIR --backup BK.ns4b \
        --entries FILE --work W --json out.json

`W` holds vendor-derived programs and audio: keep it out of the repository (D20, D128).
Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import json
import statistics
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_audio as audio
import lle_full_census as census
import numpy as np

#: Run length: the census note off at tick 9,500 and about 1 s after it.
TICKS = 33_500
RATE = 43_402
#: Windows after the note off, seconds.
WINDOWS = {"100_300ms": (0.1, 0.3), "300_600ms": (0.3, 0.6), "600_1000ms": (0.6, 1.0)}
SETS = {
    "default": [],
    "release_time": ["--firmware-piano-release-time"],
    "shaped": ["--firmware-piano-shaped-release"],
    "both": ["--firmware-piano-release-time", "--firmware-piano-shaped-release"],
    "unison": ["--piano-unison-fw"],
    "slew": ["--piano-slew-fw"],
    "keyup_rate": ["--firmware-piano-keyup-rate"],
    "keyup_rate_shaped": ["--firmware-piano-keyup-rate", "--firmware-piano-shaped-release"],
    "keyup_rate_time": ["--firmware-piano-keyup-rate", "--firmware-piano-release-time"],
}
#: Variants of a `--hold-ticks` run.
HOLD_SETS = {
    "default": [],
    "extra_mute": ["--firmware-piano-extra-mute"],
    "slew": ["--piano-slew-fw"],
}
#: Level under the first window below which held curves are not told apart.
HOLD_FLOOR_DB = -40.0
#: Spans of the release curve compared with the LLE, ms after the note off.
SPANS = {"0_180ms": (0, 180), "100_300ms": (100, 300), "300_600ms": (300, 600)}
#: Level under the held level below which the curves are not told apart.
CURVE_FLOOR_DB = -60.0
#: Change of the mean gap that counts as closer or further.
MOVED_DB = 1.0
#: Level of a digitally silent window.
FLOOR_DB = -120.0


def level_db(x: np.ndarray) -> float:
    power = float(np.mean(x**2)) if x.size else 0.0
    return max(FLOOR_DB, 10.0 * np.log10(power)) if power > 0 else FLOOR_DB


def release_shape(x: np.ndarray, off: int, rate: int = RATE) -> dict | None:
    """Levels after the note off at frame `off`, in dB over the 40 ms held before it: `jump` is the
    loudest 10 ms of the first 100 ms. `None` when nothing sounds while the key is held."""
    held = level_db(x[max(off - int(0.04 * rate), 0) : off])
    if held <= FLOOR_DB:
        return None
    step = int(0.01 * rate)
    jump = max(level_db(x[off + k * step : off + (k + 1) * step]) for k in range(10))
    out = {"jump": round(float(jump - held), 2)}
    for name, (a, b) in WINDOWS.items():
        out[name] = round(float(level_db(x[off + int(a * rate) : off + int(b * rate)]) - held), 2)
    return out


def release_curve(x: np.ndarray, off: int, rate: int = RATE) -> list[float] | None:
    """Level of every 10 ms of the second after the note off, in dB over the 40 ms held before it.
    `None` when nothing sounds while the key is held."""
    held = level_db(x[max(off - int(0.04 * rate), 0) : off])
    if held <= FLOOR_DB:
        return None
    step = int(0.01 * rate)
    return [round(level_db(x[off + k * step : off + (k + 1) * step]) - held, 2) for k in range(100)]


def curve_gap(a: list[float], b: list[float], span: tuple[int, int]) -> float:
    """Mean absolute gap of two release curves over `span` (ms), floored at `CURVE_FLOOR_DB`."""
    lo, hi = span[0] // 10, span[1] // 10
    x, y = (np.maximum(np.asarray(c[lo:hi]), CURVE_FLOOR_DB) for c in (a, b))
    return float(np.mean(np.abs(x - y)))


def onset(x: np.ndarray, on: int, off: int, rate: int = RATE) -> dict | None:
    """`rise_ms`: from 10 to 90 % of the peak of the first 250 ms, in 1 ms steps; `held_db`: the
    level while the key is down. `None` when the note is silent."""
    step = max(rate // 1000, 1)
    mono = np.abs(x[on : on + rate // 4]).max(axis=1)
    env = np.array([mono[k : k + step].max() for k in range(0, len(mono) - step + 1, step)])
    if env.size == 0 or env.max() <= 0:
        return None
    first = [int(np.argmax(env >= part * env.max())) for part in (0.1, 0.9)]
    return {
        "rise_ms": round((first[1] - first[0]) * step / rate * 1000, 2),
        "held_db": round(level_db(x[on:off]), 2),
    }


def compare(rows: list[dict], sides: list[str]) -> dict:
    """Per span and variant: median and mean gap to the LLE, and the programs moved closer or
    further than the default."""
    got = [r for r in rows if r.get("lle_curve") and all(r["curves"].get(s) for s in sides)]
    out = {}
    for name, span in SPANS.items() if got else []:
        base = [curve_gap(r["curves"]["default"], r["lle_curve"], span) for r in got]
        out[name] = {}
        for side in sides:
            gaps = [curve_gap(r["curves"][side], r["lle_curve"], span) for r in got]
            moved = [g - b for g, b in zip(gaps, base, strict=True)]
            out[name][side] = {
                "median": round(statistics.median(gaps), 2),
                "mean": round(statistics.mean(gaps), 2),
                "closer": sum(m < -MOVED_DB for m in moved),
                "further": sum(m > MOVED_DB for m in moved),
                "n": len(got),
            }
    return out


def level_gaps(rows: list[dict]) -> dict[str, float]:
    """Native default minus LLE held level per program, minus the median of the run."""
    raw = {
        r["program"]: r["onsets"]["default"]["held_db"] - r["onsets"]["lle"]["held_db"]
        for r in rows
        if r.get("onsets", {}).get("lle") and r["onsets"].get("default")
    }
    if not raw:
        return {}
    mid = statistics.median(raw.values())
    return {name: round(gap - mid, 2) for name, gap in raw.items()}


def summarize(rows: list[dict], sides: list[str]) -> dict:
    """Median of every measure per side, and how many programs jump by more than 3 dB."""
    out = {}
    for side in sides:
        got = [r[side] for r in rows if r.get(side)]
        if got:
            out[side] = {k: round(statistics.median(g[k] for g in got), 2) for k in got[0]}
            out[side]["n"] = len(got)
            out[side]["jump_over_3db"] = sum(1 for g in got if g["jump"] > 3.0)
    return out


def decay_curve(x: np.ndarray, on: int, off: int, rate: int = RATE) -> list[float] | None:
    """Level of every 100 ms of the held note, in dB over its second 100 ms (the first holds the
    attack). `None` when the note is silent there."""
    step = int(0.1 * rate)
    levels = [level_db(x[k : k + step]) for k in range(on + step, off - step + 1, step)]
    if not levels or levels[0] <= FLOOR_DB:
        return None
    return [round(v - levels[0], 2) for v in levels]


def decay_gap(a: list[float], b: list[float]) -> float:
    """Mean absolute gap of two held curves, floored at `HOLD_FLOOR_DB`."""
    n = min(len(a), len(b))
    x, y = (np.maximum(np.asarray(c[:n]), HOLD_FLOOR_DB) for c in (a, b))
    return float(np.mean(np.abs(x - y)))


def held_report(rows: list[dict], sides: list[str]) -> dict:
    """Per variant: median and mean held gap to the LLE, programs within 0.5 dB and over 1 dB,
    and those moved closer or further than the default by more than 0.5 dB."""
    got = [r for r in rows if r.get("lle") and all(r.get(s) for s in sides)]
    if not got:
        return {}
    base = [decay_gap(r["default"], r["lle"]) for r in got]
    out = {}
    for side in sides:
        gaps = [decay_gap(r[side], r["lle"]) for r in got]
        moved = [g - b for g, b in zip(gaps, base, strict=True)]
        out[side] = {
            "median": round(statistics.median(gaps), 2),
            "mean": round(statistics.mean(gaps), 2),
            "within_0.5db": sum(g <= 0.5 for g in gaps),
            "over_1db": sum(g > 1.0 for g in gaps),
            "closer": sum(m < -0.5 for m in moved),
            "further": sum(m > 0.5 for m in moved),
            "n": len(got),
        }
    return out


def selected(row: dict, mixed: bool) -> bool:
    """Whether an entry of the census index is measured: piano only on layer A, or with `mixed`
    every entry with a piano."""
    if "error" in row or "piano" not in row["engines"]:
        return False
    if mixed:
        return True
    return census.piano_only(row) and row["piano_layer"] == "A" and not row["piano_one_of_two"]


def native_flags(flags: list[str], ablate: str | None) -> list[str]:
    """The options of one native variant, with the ablation of the run."""
    return [*flags, "--ablate", ablate] if ablate else list(flags)


def measure_file(path: Path) -> tuple[dict | None, list[float] | None, dict | None]:
    """Release shape, release curve and onset of one render."""
    x = audio.read_wav(path)
    on, off = (round(len(x) * t / TICKS) for t in (census.NOTE_ON, census.NOTE_OFF))
    return release_shape(x, off), release_curve(x, off), onset(x, on, off)


def report_held(a, base: Path, index: list[dict], ran: list[bool]) -> int:  # pragma: no cover
    def curve(path: Path) -> list[float] | None:
        x = audio.read_wav(path)
        on, off = (round(len(x) * t / census.TICKS) for t in (census.NOTE_ON, census.NOTE_OFF))
        return decay_curve(x, on, off)

    rows, failed = [], []
    for row, ok in zip(index, ran, strict=True):
        slug = row["slug"]
        if not ok:
            failed.append(slug)
            continue
        out = {"program": slug, "lle": curve(census.paths(base, slug, "dry")[0])}
        for name in HOLD_SETS:
            out[name] = curve(a.work / name / "native" / f"{slug}.dry.wav")
        rows.append(out)
    summary = held_report(rows, list(HOLD_SETS))
    result = {"summary": summary, "failed": failed, "rows": rows}
    a.json.write_text(json.dumps(result, indent=1) + "\n")
    print(json.dumps(summary, indent=1), f"\nfailed: {len(failed)}")
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    for name in ("bin", "lle-dir", "backup", "entries", "work", "json"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--mixed", action="store_true")
    ap.add_argument(
        "--ablate",
        help="passed to lle_census_native: `pianosolo` measures every "
        "piano program with its organ and synth layers off, on both sides",
    )
    ap.add_argument("--hold-ticks", type=int)
    a = ap.parse_args(argv)
    census.TICKS = TICKS
    sets = SETS
    if a.hold_ticks:
        census.NOTE_OFF = census.NOTE_ON + a.hold_ticks
        census.TICKS = census.NOTE_OFF + 1500
        sets = HOLD_SETS
    for name, flags in sets.items():
        cmd = census.native_command(
            a.bin / "lle_census_native", a.backup, a.work / name, a.jobs, a.entries
        )
        subprocess.run([*cmd, *native_flags(flags, a.ablate)], check=True, capture_output=True)
    base = a.work / "default"
    index = [r for r in census.load_index(base) if selected(r, a.mixed)]
    exe = (a.bin / "lle_engine_run").resolve()
    census.claim_work(base, census.oracle_stamp(a.lle_dir, exe))

    def oracle(row: dict) -> bool:
        if census.done(base, row["slug"], "dry"):
            return True
        return census.run_oracle(base, a.lle_dir, exe, row, "dry")["rc"] == 0

    with ThreadPoolExecutor(a.jobs) as pool:
        ran = list(pool.map(oracle, index))
    if a.hold_ticks:
        return report_held(a, base, index, ran)
    rows, failed = [], []
    for row, ok in zip(index, ran, strict=True):
        slug = row["slug"]
        if not ok:
            failed.append(slug)
            continue
        out = {"program": slug, "curves": {}, "onsets": {}}
        out["lle"], out["lle_curve"], out["onsets"]["lle"] = measure_file(
            census.paths(base, slug, "dry")[0]
        )
        for name in SETS:
            wav = a.work / name / "native" / f"{slug}.dry.wav"
            out[name], out["curves"][name], out["onsets"][name] = measure_file(wav)
        rows.append(out)
    summary = summarize(rows, ["lle", *SETS])
    summary["compare"] = compare(rows, list(SETS))
    summary["level_gap_db"] = level_gaps(rows)
    result = {"summary": summary, "failed": failed, "rows": rows}
    a.json.write_text(json.dumps(result, indent=1) + "\n")
    print(json.dumps(summary, indent=1), f"\nfailed: {len(failed)}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
