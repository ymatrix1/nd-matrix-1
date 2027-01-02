#!/usr/bin/env python3
"""Check the firmware Analog delay (`delay_analog_fw`, `--fx-delay-analog`) against the full LLE.

The delay alone, same input: the LLE's effects-off audio of a program goes into the native rack of
that program with only the delay on (`fx_same_input`), and the result is compared, sample aligned,
with the LLE's render of the same program with only the delay on. Both native states are judged,
the default (the engine model) and `delay_analog_fw`.

    cargo build --release -p nord-core --bin ns4
    cargo build --release -p nord-tools --bin fx_same_input --bin lle_census_native \
        --bin lle_engine_run
    uv run python tools/lle_delay_analog.py list --backup BK.ns4b --out list.txt
    target/release/lle_census_native BK.ns4b W --only-file list.txt --jobs 2 --no-dry \\
        --ticks 30000 --event 1500:on:60:100 --event 9500:off:60
    uv run python tools/lle_delay_analog.py oracle --census W --work O --lle-dir DIR
    uv run python tools/lle_delay_analog.py compare --work O --out S \
        --csv docs/research/data/fx-delay-analog-lle.csv

`DIR` is the image directory of `lle_full_census.py`. `oracle` renders the LLE with the firmware
routing and FX call rate (`ENV`) for `TICKS` ticks: the effects-off render of each program, then
the delay-only one.

`list` names the factory programs with an Analog delay in a layer that sounds. `compare` exits 1
when a program is worse with the firmware model than without it. Programs with several sounding
sources are not covered (`fx_same_input`). `W`, `O` and `S` hold vendor-derived programs and
audio: keep them out of the repository (D20, D128); the CSV holds numbers and program names only.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import arm_program_routing as apr
import fx_delay_census as dc
import lle_census_audio as au
import lle_census_metrics as cm
import lle_full_census as fc
import numpy as np

#: ASSUMED: length of an oracle render (1.25 s at 24,000 ticks a second), long enough for the
#: repeats of the factory delays; the note is the census note.
TICKS = 30_000
#: The oracle settings of the firmware routing and FX call rate (`lle_full_census.py`).
ENV = {"NS4_LLE_FW_ROUTING": "1", "NS4_LLE_FX_FW_RATE": "1", "NS4_LLE_FX_FIR": "1"}
#: ASSUMED: level offsets (native over oracle, dB) of `fx_same_input`, the census medians of the
#: run of `docs/research/fx-delay-analog.md` s5.
OFFSET_DB, PIANO_OFFSET_DB = 9.1, 6.15
#: ASSUMED: the latency between the two renders is searched within this many samples.
MAX_LAG = 200
#: ASSUMED: a residual that moves by more than this is better or worse.
MOVED_DB = 0.5
#: The line stage is off in both, so that the pair isolates the Analog model whatever is default.
STATES = {
    "engine": "no_delay_line,no_delay_analog_fw",
    "firmware": "no_delay_line,delay_analog_fw",
}
METRICS = ("level", "colour", "tail", "width")


def lag_of(native: np.ndarray, oracle: np.ndarray) -> int:
    """Samples `native` runs behind `oracle`, from the cross correlation of the mono mixes."""
    n = 1 << int(np.ceil(np.log2(len(native) + len(oracle))))
    spec = np.fft.rfft(native.mean(axis=1), n) * np.conj(np.fft.rfft(oracle.mean(axis=1), n))
    c = np.fft.irfft(spec, n)
    around = np.concatenate([c[-MAX_LAG:], c[: MAX_LAG + 1]])
    return int(np.argmax(around)) - MAX_LAG


def residual_db(native: np.ndarray, oracle: np.ndarray) -> float:
    """Power of the aligned difference over the oracle's power, in dB."""
    k = lag_of(native, oracle)
    a, b = native[max(k, 0) :], oracle[max(-k, 0) :]
    n = min(len(a), len(b))
    power = float(np.mean(b[:n] ** 2))
    return au.db(float(np.mean((a[:n] - b[:n]) ** 2)) / power) if power > 0 else 0.0


def delay_rows(rows: list[dict]) -> list[dict]:
    """The delay-only variants of an `fx_same_input --split` index."""
    return [r for r in rows if r["slug"].endswith(".dly")]


def verdict(rows: list[dict]) -> dict[str, list[str]]:
    """Programs whose residual moved by more than [`MOVED_DB`] with the firmware model."""
    out: dict[str, list[str]] = {"better": [], "worse": []}
    for r in rows:
        delta = float(r["firmware_residual"]) - float(r["engine_residual"])
        if abs(delta) > MOVED_DB:
            out["worse" if delta > 0 else "better"].append(r["slug"])
    return out


def analog_entries(backup: Path, ns4: Path) -> list[str]:  # pragma: no cover - local backup
    with zipfile.ZipFile(backup) as archive:
        names = [n for n in archive.namelist() if n.endswith(".ns4p")]
        blobs = [archive.read(n) for n in names]
    with ThreadPoolExecutor(4) as pool:
        decoded = list(pool.map(lambda b: dc.decode(ns4, b), blobs))
    out = []
    for name, blob, program in zip(names, blobs, decoded, strict=True):
        views = apr.scene_views(blob[apr.HEADER : apr.HEADER + 820])[0]
        sections = ("organ", "piano", "synth")
        if any(dc.is_analog(b) for b in dc.delays(program, views, sections)):
            out.append(name)
    return out


def render(ns: argparse.Namespace, work: Path, rows: list[dict], variant: str) -> None:
    """One LLE render per row that lacks it; raises on a failed run."""  # pragma: no cover
    engine = (ns.bin / "lle_engine_run").resolve()
    todo = [r for r in rows if not fc.done(work, r["slug"], variant)]
    with ThreadPoolExecutor(ns.jobs) as pool:
        done = pool.map(lambda r: fc.run_oracle(work, ns.lle_dir, engine, r, variant), todo)
        failed = sum(r["rc"] != 0 for r in done)
    if failed:
        raise SystemExit(f"{failed} of {len(todo)} {variant} renders failed")


def oracle(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    os.environ.update(ENV)
    fc.TICKS = TICKS
    census = [r for r in fc.load_index(ns.census) if "error" not in r]
    render(ns, ns.census, census, "dry")
    exe = [str(ns.bin / "fx_same_input"), "--work", str(ns.census), "--out", str(ns.work)]
    subprocess.run([*exe, "--split", ",".join(r["slug"] for r in census)], check=True)
    rows = delay_rows(fc.load_index(ns.work))
    (ns.work / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
    render(ns, ns.work, rows, "wet")
    return 0


def compare(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    au.TAIL = (au.TAIL[0], au.frame_of_tick(TICKS))
    for state, switches in STATES.items():
        cmd = [str(ns.bin / "fx_same_input"), "--work", str(ns.work), "--out", str(ns.out / state)]
        cmd += ["--offset-db", str(OFFSET_DB), "--piano-offset-db", str(PIANO_OFFSET_DB)]
        subprocess.run([*cmd, *(["--fx-on", switches] if switches else [])], check=True)
    rows = []
    for line in (ns.out / "firmware" / "index.jsonl").read_text().splitlines():
        slug = json.loads(line)["slug"]
        wet = au.read_wav(fc.paths(ns.work, slug, "wet")[0])
        row: dict[str, str] = {"slug": slug.removesuffix(".dly")}
        for state in STATES:
            native = au.read_wav(ns.out / state / f"{slug}.wav")
            gap = au.compare(au.measure(native), au.measure(wet))
            row[f"{state}_residual"] = cm.fmt(residual_db(native, wet))
            row.update({f"{state}_{m}": cm.fmt(gap[m]) for m in METRICS})
        rows.append(row)
    rows.sort(key=lambda r: -float(r["firmware_residual"]))
    with ns.csv.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    moved = verdict(rows)
    print(f"{len(rows)} programs: better {len(moved['better'])}, worse {len(moved['worse'])}")
    print(" ".join(moved["worse"]))
    return 1 if moved["worse"] else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("list")
    p.add_argument("--backup", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p = sub.add_parser("oracle")
    p.add_argument("--census", type=Path, required=True)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--lle-dir", type=Path, required=True)
    p.add_argument("--jobs", type=int, default=4)
    p = sub.add_parser("compare")
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--csv", type=Path, required=True)
    for s in sub.choices.values():
        s.add_argument("--bin", type=Path, default=Path("target/release"))
    ns = ap.parse_args(argv)
    if ns.cmd == "list":
        ns.out.write_text("".join(f"{n}\n" for n in analog_entries(ns.backup, ns.bin / "ns4")))
        return 0
    return oracle(ns) if ns.cmd == "oracle" else compare(ns)


if __name__ == "__main__":
    sys.exit(main())
