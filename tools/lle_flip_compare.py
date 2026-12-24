#!/usr/bin/env python3
"""Did a default flip move the native engine away from the LLE oracle?

One census work directory (`lle_full_census.py run`) is the reference and holds the oracle
renders. Every other state is a `lle_census_native` output of the same note into its own
directory (another binary or opt-out flags); it is judged against the same oracle renders.

    uv run python tools/lle_flip_compare.py compare --reference W \
        --state leg=Wleg --state b0=Wb0 --out docs/research/data/X.csv --pair b0:ref
    uv run python tools/lle_flip_compare.py pitch --work W
    uv run python tools/lle_flip_compare.py note --work N48 --note 48 --only-file list.txt \
        --lle-dir DIR --backup BK.ns4b

`excess` of a render is the sum over level, colour, tail and width of how far each gap is past
its census limit, in units of that limit (the limits are ASSUMED, `lle_census_metrics.LIMITS`).
Level is relative to the median dry gap of the reference state per oracle configuration.
A program moves away between two states when its dry excess grows by more than `MOVED`.
`pitch` reports programs whose oracle render is transposed against the native one.
"""

from __future__ import annotations

import argparse
import csv
import subprocess
import sys
from pathlib import Path

import lle_census_audio as au
import lle_census_metrics as cm
import lle_full_census as fc
import numpy as np

#: ASSUMED: excess change that counts as a move, and as a severe one.
MOVED = 0.3
SEVERE = 1.0
METRICS = ("level", "colour", "tail", "width")
BANDS = ("mid", "high", "air")
#: ASSUMED: pitch search grid (cents) and the thresholds that call a render transposed.
STEP = 5
GRID = 40 * 2 ** (np.arange(0, 6 * 1200, STEP) / 1200)


def excess(row: dict, prefix: str, medians: dict) -> tuple[float | None, dict]:
    """Excess and gaps of one `measure_row`, `None` without that render pair."""
    if row["status"] != "ok" or row[f"{prefix}_level"] == "":
        return None, {}
    gaps = {k: float(row[f"{prefix}_{k}"]) for k in METRICS}
    gaps["level"] -= medians.get(row["config"], 0.0)
    total = sum(max(abs(gaps[k]) / cm.LIMITS[k] - 1.0, 0.0) for k in METRICS)
    gaps.update({k: float(row[f"{prefix}_{k}"]) for k in BANDS})
    return total, gaps


def unjudged(engines: str, flags: str) -> str:
    """Why the oracle cannot judge a program, empty when it can. Mixed programs are judged on
    the native render without the piano."""
    if engines == "piano":
        return "piano only"
    if set(flags.split()) & {"sample_octave", "sample_stand_in"}:
        return "sample stand-in or layer octave"
    return ""


def moves(rows: list[dict], before: str, after: str) -> dict:
    """Judged programs that moved away from or towards the oracle between two states."""
    deltas = []
    for r in rows:
        a, b = r.get(f"{before}_dry_E"), r.get(f"{after}_dry_E")
        if not unjudged(r["engines"], r["flags"]) and a and b:
            deltas.append((float(b) - float(a), r["slug"]))
    worse = sorted((d for d in deltas if d[0] > MOVED), reverse=True)
    return {
        "judged": len(deltas),
        "worse": [s for _, s in worse],
        "severe": sum(d > SEVERE for d, _ in worse),
        "better": sum(d < -MOVED for d, _ in deltas),
        "net": sum(d for d, _ in deltas),
    }


def measured(work: Path, reference: Path) -> dict[str, dict]:
    """`measure_row` of every program of `work` against the oracle renders of `reference`."""
    link = work / "lle"
    if work != reference and not link.exists():
        link.symlink_to((reference / "lle").resolve())
    return {r["slug"]: cm.measure_row(work, r) for r in fc.load_index(work) if "error" not in r}


def table(states: dict[str, dict[str, dict]], scale: float | None = None) -> list[dict]:
    """One wide row per program of the `ref` state. `scale` replaces the medians of the reference
    state, which mean nothing over a handful of programs."""
    medians = cm.medians(list(states["ref"].values()))
    if scale is not None:
        medians = dict.fromkeys(medians, scale)
    out = []
    for slug, row in states["ref"].items():
        wide = {"slug": slug, "engines": row["engines"], "flags": row["flags"], "fx": row["fx"]}
        for name, rows in states.items():
            other = rows[slug]
            wide[f"{name}_status"] = other["status"]
            for prefix in ("dry", "wet"):
                total, gaps = excess(other, prefix, medians)
                wide[f"{name}_{prefix}_E"] = "" if total is None else f"{total:.2f}"
                for k in (*METRICS, *BANDS):
                    wide[f"{name}_{prefix}_{k}"] = f"{gaps[k]:.1f}" if gaps else ""
        out.append(wide)
    return out


def cmd_compare(ns: argparse.Namespace) -> int:
    reference = ns.reference.resolve()
    states = {"ref": measured(reference, reference)}
    for item in ns.state:
        name, _, path = item.partition("=")
        states[name] = measured(Path(path).resolve(), reference)
    rows = table(states, ns.scale)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    for pair in ns.pair:
        before, _, after = pair.partition(":")
        m = moves(rows, before, after)
        print(
            f"{before} -> {after}: judged {m['judged']}, worse {len(m['worse'])}, "
            f"severe {m['severe']}, better {m['better']}, net {m['net']:+.1f}"
        )
        print(" ", " ".join(m["worse"]))
    return 0


def spectrum(x: np.ndarray, rate: float) -> np.ndarray:
    """Zero-mean log magnitude of `x` on the log-frequency `GRID`."""
    n = 1 << 16
    m = np.abs(np.fft.rfft(x * np.hanning(len(x)), n))
    v = np.log1p(np.interp(GRID, np.fft.rfftfreq(n, 1 / rate), m) / (m.max() + 1e-12) * 100)
    return v - v.mean()


def offset(a: np.ndarray, b: np.ndarray) -> tuple[int, float, float]:
    """Best shift of `a` against `b` in cents, its correlation and the correlation unshifted."""
    lags = range(-600 // STEP, 600 // STEP + 1)
    c = [
        np.dot(a[max(k, 0) : len(a) + min(k, 0)], b[max(-k, 0) : len(b) + min(-k, 0)]) for k in lags
    ]
    best = int(np.argmax(c))
    norm = np.linalg.norm(a) * np.linalg.norm(b) + 1e-12
    return lags[best] * STEP, float(c[best] / norm), float(c[len(c) // 2] / norm)


def onset_spectrum(path: Path) -> np.ndarray:
    """Spectrum of 0.1 to 0.34 s of a census render."""
    x = au.read_wav(path).mean(axis=1).astype(float)
    return spectrum(x[int(au.RATE * 0.1) : int(au.RATE * 0.34)], au.RATE)


def cmd_pitch(ns: argparse.Namespace) -> int:
    work, count = ns.work.resolve(), 0
    for row in fc.load_index(work):
        if "error" in row or not fc.done(work, row["slug"], "dry"):
            continue
        native = work / "native" / f"{row['slug']}.{fc.native_variant(row, 'dry')}.wav"
        oracle = fc.paths(work, row["slug"], "dry")[0]
        cents, best, zero = offset(onset_spectrum(oracle), onset_spectrum(native))
        count += 1
        if abs(cents) >= 40 and best > 0.6 and best - zero > 0.15:
            print(f"{row['slug']} {cents:+d} cents, correlation {best:.2f} (unshifted {zero:.2f})")
    print(f"{count} programs measured")
    return 0


def note_script(note: int) -> list[str]:
    """The census note (same tick times and velocity) on another key."""
    return [f"{fc.NOTE_ON}:on:{note}:{fc.VELOCITY}", f"{fc.NOTE_OFF}:off:{note}"]


def cmd_note(ns: argparse.Namespace) -> int:
    """A small census on another key: native and oracle of the programs in `--only-file`."""
    work, script = ns.work.resolve(), note_script(ns.note)
    work.mkdir(parents=True, exist_ok=True)
    native = ns.bin / "lle_census_native"
    subprocess.run(fc.native_command(native, ns.backup, work, 1, ns.only_file, script), check=True)
    exe = (ns.bin / "lle_engine_run").resolve()
    failed = 0
    for row, variant in fc.jobs_of(fc.load_index(work), work):
        result = fc.run_oracle(work, ns.lle_dir, exe, row, variant, script=script)
        failed += result["rc"] != 0
    return 1 if failed else 0


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("compare", help="judge several native states against one oracle")
    c.add_argument("--reference", type=Path, required=True, help="census dir, the `ref` state")
    c.add_argument("--state", action="append", default=[], metavar="NAME=DIR")
    c.add_argument("--pair", action="append", default=[], metavar="BEFORE:AFTER")
    c.add_argument("--out", type=Path, required=True)
    c.add_argument("--scale", type=float, help="oracle level scale in dB, instead of the medians")
    c.set_defaults(func=cmd_compare)
    p = sub.add_parser("pitch", help="programs the oracle renders transposed")
    p.add_argument("--work", type=Path, required=True)
    p.set_defaults(func=cmd_pitch)
    n = sub.add_parser("note", help="reference of a few programs on another key")
    n.add_argument("--work", type=Path, required=True)
    n.add_argument("--note", type=int, required=True)
    n.add_argument("--only-file", type=Path, required=True)
    n.add_argument("--lle-dir", type=Path, required=True)
    n.add_argument("--backup", type=Path, required=True)
    n.add_argument("--bin", type=Path, default=Path("target/release"))
    n.set_defaults(func=cmd_note)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    sys.exit(main())
