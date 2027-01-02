#!/usr/bin/env python3
"""Check the firmware delay line stage (`delay_line`, `--fx-delay-line`) against the full LLE.

The delay alone, same input, as in `lle_delay_analog.py`: the LLE's effects-off audio of a program
goes into the native rack of that program with only the delay on (`fx_same_input`), and the result
is compared, sample aligned, with the LLE's render of the same program with only the delay on.
States (`STATES`): both ports off, the line stage alone (the default), the Analog model alone, both,
and both with `delay_bus_scale`.

    cargo build --release -p nord-core --bin ns4
    cargo build --release -p nord-tools --bin fx_same_input --bin lle_census_native \
        --bin lle_engine_run
    target/release/lle_census_native BK.ns4b W --no-dry --ticks 100 --event 10:on:60:100
    uv run python tools/lle_delay_line.py oracle --census W --work O --lle-dir DIR
    uv run python tools/lle_delay_line.py compare --work O --out S \
        --csv docs/research/data/fx-delay-line-lle.csv

The first command only writes the programs and their index. `DIR` is the image directory of
`lle_full_census.py`. Every program with a delay and one sounding source is compared.

`compare` exits 1 when a program is worse with the default (`line`) than with neither. Programs with
several sounding sources are not covered (`fx_same_input`). `W`, `O` and `S` hold vendor-derived
programs and audio: keep them out of the repository (D20, D128); the CSV holds
numbers and program names only.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import subprocess
import sys
import wave
from pathlib import Path

import lle_census_audio as au
import lle_census_metrics as cm
import lle_delay_analog as da
import lle_full_census as fc
import lle_to_rotary

#: State name to `fx_same_input --fx-on` value, every switch named so that a default change does
#: not move a state. `engine` is the default before D2150, `line` the one after it.
STATES = {
    "engine": "no_delay_line,no_delay_analog_fw",
    "line": "delay_line,no_delay_analog_fw",
    "analog": "no_delay_line,delay_analog_fw",
    "both": "delay_line,delay_analog_fw",
    "both_bus": "delay_line,delay_analog_fw,delay_bus_scale",
}


def has_delay(row: dict) -> bool:
    """Whether a census row has a delay on."""
    return any("dly" in block.split(":")[1].split(",") for block in row.get("fx", "").split())


def on_firmware_routing(row: dict) -> dict:
    """The row without the `piano_to_rotary` limit. Both programs of the check have the amp off,
    so nothing goes To Rotary: the effects-off and the delay-only render then run on the same
    routing as every other program."""
    limits = [x for x in row.get("oracle_limits", []) if x != lle_to_rotary.LIMIT]
    return row | {"oracle_limits": limits}


def moved(rows: list[dict], state: str) -> dict[str, list[str]]:
    """Programs whose residual moved by more than `da.MOVED_DB` with `state`."""
    paired = [
        {
            "slug": r["slug"],
            "engine_residual": r["engine_residual"],
            "firmware_residual": r[f"{state}_residual"],
        }
        for r in rows
    ]
    return da.verdict(paired)


def oracle(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    os.environ.update(da.ENV)
    fc.TICKS = da.TICKS
    rows = [r for r in fc.load_index(ns.census) if "error" not in r and has_delay(r)]
    ns.work.mkdir(parents=True, exist_ok=True)
    # programs with several sounding sources are dropped by `fx_same_input`: find them first, so
    # that no LLE render is spent on them
    single = single_source_slugs(ns, rows)
    rows = [on_firmware_routing(r) for r in rows if r["slug"] in single]
    print(f"{len(rows)} programs with one sounding source")
    da.render(ns, ns.census, rows, "dry")
    da_split(ns, ns.work, rows)
    split = [on_firmware_routing(r) for r in da.delay_rows(fc.load_index(ns.work))]
    (ns.work / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in split))
    da.render(ns, ns.work, split, "wet")
    return 0


def single_source_slugs(ns: argparse.Namespace, rows: list[dict]) -> set[str]:  # pragma: no cover
    """The programs `fx_same_input` renders. It decides from the program, but skips a row without
    effects-off audio: a short stand-in WAV is enough for the question."""
    probe = ns.work / "probe"
    (probe / "lle").mkdir(parents=True, exist_ok=True)
    (probe / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
    for r in rows:
        stand_in(fc.paths(probe, r["slug"], "dry")[0])
    out = probe / "out"
    exe = [str(ns.bin / "fx_same_input"), "--work", str(probe), "--out", str(out)]
    subprocess.run(exe, check=True)
    return {r["slug"] for r in fc.load_index(out)}


def stand_in(path: Path, frames: int = 480) -> None:
    """A short stereo 16-bit WAV that is not silent."""
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(48_000)
        w.writeframes(
            b"".join(
                (1000 * (-1) ** i).to_bytes(2, "little", signed=True) * 2 for i in range(frames)
            )
        )


def da_split(ns: argparse.Namespace, out: Path, rows: list[dict]) -> None:  # pragma: no cover
    exe = [str(ns.bin / "fx_same_input"), "--work", str(ns.census), "--out", str(out)]
    subprocess.run([*exe, "--split", ",".join(r["slug"] for r in rows)], check=True)


def compare(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    au.TAIL = (au.TAIL[0], au.frame_of_tick(da.TICKS))
    for state, switches in STATES.items():
        cmd = [str(ns.bin / "fx_same_input"), "--work", str(ns.work), "--out", str(ns.out / state)]
        cmd += ["--offset-db", str(da.OFFSET_DB), "--piano-offset-db", str(da.PIANO_OFFSET_DB)]
        subprocess.run([*cmd, *(["--fx-on", switches] if switches else [])], check=True)
    rows = []
    for line in (ns.out / "engine" / "index.jsonl").read_text().splitlines():
        record = json.loads(line)
        slug = record["slug"]
        if "error" in record:
            print(f"{slug}: {record['error']}")
            continue
        wet = au.read_wav(fc.paths(ns.work, slug, "wet")[0])
        row: dict[str, str] = {"slug": slug.removesuffix(".dly")}
        for state in STATES:
            native = au.read_wav(ns.out / state / f"{slug}.wav")
            gap = au.compare(au.measure(native), au.measure(wet))
            row[f"{state}_residual"] = cm.fmt(da.residual_db(native, wet))
            row.update({f"{state}_{m}": cm.fmt(gap[m]) for m in da.METRICS})
        rows.append(row)
    rows.sort(key=lambda r: r["slug"])
    with ns.csv.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    results = {state: moved(rows, state) for state in list(STATES)[1:]}
    for state, result in results.items():
        counts = f"better {len(result['better'])}, worse {len(result['worse'])}"
        print(f"{state}: {len(rows)} programs, {counts}: {' '.join(result['worse'])}")
    return 1 if results["line"]["worse"] else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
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
    return oracle(ns) if ns.cmd == "oracle" else compare(ns)


if __name__ == "__main__":
    sys.exit(main())
