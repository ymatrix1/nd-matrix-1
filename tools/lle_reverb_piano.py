#!/usr/bin/env python3
"""Check the firmware piano reverb routine (`--fx-reverb-piano-routine`) against the full LLE.

The reverb alone, same input: the LLE's effects-off audio of a piano-only program goes into the
native rack of that program with only the reverb on (`fx_same_input`), and the result is compared,
sample aligned, with the LLE's render of the same program with only the reverb on. Both native
states are judged, the 4-frame routine (`no_reverb_piano_routine`) and `reverb_piano_routine`.
Both are named explicitly, so that the run reads the same before and after a default change.

    cargo build --release -p nord-tools --bin fx_same_input --bin lle_census_native \
        --bin lle_engine_run
    target/release/lle_census_native BK.ns4b W --no-dry --ticks 100 --event 10:on:60:100
    uv run python tools/lle_reverb_piano.py oracle --census W --work O --lle-dir DIR
    uv run python tools/lle_reverb_piano.py compare --census W --work O --out S \
        --csv docs/research/data/fx-reverb-piano-lle.csv

The first command only writes the programs and their index. `DIR` is the image directory of
`lle_full_census.py`. `oracle` renders the piano-only programs with a reverb through the LLE with
the firmware routing and FX call rate: the effects-off render, then the reverb-only one.
`--per-type N` keeps the first `N` programs of each reverb type.

`compare` exits 1 when a program is worse with the piano routine than without it. Programs with two
sounding piano layers are not covered (`fx_same_input`). `W`, `O` and `S` hold vendor-derived
programs and audio: keep them out of the repository (D20, D128); the CSV holds numbers and program
names only.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import subprocess
import sys
from pathlib import Path

import lle_census_audio as au
import lle_census_metrics as cm
import lle_delay_analog as da
import lle_full_census as fc
import lle_to_rotary

#: ASSUMED: length of an oracle render (1.25 s), note off at tick 9,500: 0.85 s of tail.
TICKS = 30_000
#: ASSUMED: level offset (native over oracle, dB) of a piano program, as in `lle_delay_analog.py`.
#: The reverb is linear, so the offset cancels between the input and the output.
PIANO_OFFSET_DB = da.PIANO_OFFSET_DB
STATES = {"engine": "no_reverb_piano_routine", "firmware": "reverb_piano_routine"}


def has_reverb(row: dict) -> bool:
    """Whether a census row is a piano-only program with a reverb on."""
    kinds = {k for block in row.get("fx", "").split() for k in block.split(":")[1].split(",")}
    return row.get("engines") == ["piano"] and "rvb" in kinds and row.get("reverb_type") is not None


def per_type(rows: list[dict], limit: int) -> list[dict]:
    """The first `limit` rows of each reverb type, all of them when `limit` is 0."""
    seen: dict[int, int] = {}
    out = []
    for row in rows:
        kind = row["reverb_type"]
        seen[kind] = seen.get(kind, 0) + 1
        if not limit or seen[kind] <= limit:
            out.append(row)
    return out


def on_firmware_routing(row: dict) -> dict:
    """The row without the `piano_to_rotary` limit. Both programs of the check have the amp off,
    so nothing goes To Rotary: with the limit the oracle would render them on the assumed routing
    (`lle_to_rotary.py`), which cannot judge a piano reverb."""
    limits = [x for x in row.get("oracle_limits", []) if x != lle_to_rotary.LIMIT]
    return row | {"oracle_limits": limits}


def reverb_rows(rows: list[dict]) -> list[dict]:
    """The reverb-only variants of an `fx_same_input --split` index."""
    return [r for r in rows if r["slug"].endswith(".rvb")]


def oracle(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    os.environ.update(da.ENV)
    fc.TICKS = TICKS
    rows = [r for r in fc.load_index(ns.census) if "error" not in r and has_reverb(r)]
    rows = [on_firmware_routing(r) for r in per_type(rows, ns.per_type)]
    da.render(ns, ns.census, rows, "dry")
    exe = [str(ns.bin / "fx_same_input"), "--work", str(ns.census), "--out", str(ns.work)]
    subprocess.run([*exe, "--split", ",".join(r["slug"] for r in rows)], check=True)
    split = [on_firmware_routing(r) for r in reverb_rows(fc.load_index(ns.work))]
    (ns.work / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in split))
    da.render(ns, ns.work, split, "wet")
    return 0


def compare(ns: argparse.Namespace) -> int:  # pragma: no cover - firmware
    au.TAIL = (au.TAIL[0], au.frame_of_tick(TICKS))
    for state, switches in STATES.items():
        cmd = [str(ns.bin / "fx_same_input"), "--work", str(ns.work), "--out", str(ns.out / state)]
        cmd += ["--piano-offset-db", str(PIANO_OFFSET_DB)]
        subprocess.run([*cmd, *(["--fx-on", switches] if switches else [])], check=True)
    index = {r["slug"]: r for r in fc.load_index(ns.work)}
    rows = []
    for line in (ns.out / "firmware" / "index.jsonl").read_text().splitlines():
        record = json.loads(line)
        slug = record["slug"]
        if "error" in record:
            print(f"{slug}: {record['error']}")
            continue
        wet = au.read_wav(fc.paths(ns.work, slug, "wet")[0])
        dry = au.read_wav(fc.paths(ns.census, slug.removesuffix(".rvb"), "dry")[0])
        n = min(len(wet), len(dry))
        row: dict[str, str] = {
            "slug": slug.removesuffix(".rvb"),
            "type": str(index[slug]["reverb_type"]),
            "lle_reverb_share": cm.fmt(da.residual_db(dry[:n], wet[:n])),
        }
        for state in STATES:
            native = au.read_wav(ns.out / state / f"{slug}.wav")
            gap = au.compare(au.measure(native), au.measure(wet))
            row[f"{state}_residual"] = cm.fmt(da.residual_db(native, wet))
            row.update({f"{state}_{m}": cm.fmt(gap[m]) for m in da.METRICS})
        rows.append(row)
    rows.sort(key=lambda r: (int(r["type"]), r["slug"]))
    with ns.csv.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    moved = da.verdict(rows)
    print(f"{len(rows)} programs: better {len(moved['better'])}, worse {len(moved['worse'])}")
    print(" ".join(moved["worse"]))
    return 1 if moved["worse"] else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("oracle")
    p.add_argument("--census", type=Path, required=True)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--lle-dir", type=Path, required=True)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--per-type", type=int, default=0)
    p = sub.add_parser("compare")
    p.add_argument("--census", type=Path, required=True)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--csv", type=Path, required=True)
    for s in sub.choices.values():
        s.add_argument("--bin", type=Path, default=Path("target/release"))
    ns = ap.parse_args(argv)
    return oracle(ns) if ns.cmd == "oracle" else compare(ns)


if __name__ == "__main__":
    sys.exit(main())
