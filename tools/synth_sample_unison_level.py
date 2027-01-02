#!/usr/bin/env python3
"""How much louder Unison makes one sample layer, on the LLE and natively.

For a program of a finished `lle_full_census.py` work directory it solos one `SAMPLES` layer with
its effects off and renders it with the stored Unison setting and with Unison off: on the oracle,
with the default engine and with `--sample-unison-fw`. Reported per side: the RMS that Unison adds,
and the side/mid ratio with Unison. Both are relative to the same side's Unison-off render or to
itself, so the oracle's unknown absolute level does not enter.

    export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
    uv run python tools/synth_sample_unison_level.py --work W --lle-dir DIR --backup BK.ns4b \
        --out X.csv --layer Bank_F__Glass_Pad:1 --layer Bank_B__Soul_Bass_Split:1

`W` and the renders hold vendor data: keep them out of the repository. The CSV holds program names
and derived numbers only.
"""

from __future__ import annotations

import argparse
import csv
import json
import shutil
import subprocess
import sys
from pathlib import Path

import lle_census_audio as au
import lle_full_census as fc
import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np

LAYERS = ("synth_a", "synth_b", "synth_c")
NATIVE = {"default": (), "sample-unison-fw": ("--sample-unison-fw",)}
FIELDS = ("program", "layer", "side", "unison_adds_db", "side_mid_db")


def solo(data: bytes, index: int, unison: int | None) -> bytes:
    """`data` with synth layer `index` alone, effects off, Unison `unison` (`None`: as stored)."""
    name = LAYERS[index]
    if unison is not None:
        field = sf.BY_NAME["unison"]
        bit = sf.NS4P_SYNTH_OFFSET * 8 + sf.LAYER_BASES[index] + field.offset
        data = lp.set_bits(data, bit, field.width, unison)
    data = lp.fx_off(data, name)
    return lp.isolate(data, name, lp.level_of(data, name))


def rms_db(x: np.ndarray) -> float:
    return au.db(float(np.mean(x**2)))


def side_mid_db(x: np.ndarray) -> float:
    left, right = x[:, 0], x[:, 1]
    return au.db(float(np.mean(((left - right) / 2) ** 2))) - au.db(
        float(np.mean(((left + right) / 2) ** 2))
    )


def row_of(slug: str, index: int, side: str, stored: np.ndarray, off: np.ndarray) -> dict:
    values = (
        slug,
        LAYERS[index],
        side,
        f"{rms_db(stored) - rms_db(off):.1f}",
        f"{side_mid_db(stored):.1f}",
    )
    return dict(zip(FIELDS, values, strict=True))


def native(ns: argparse.Namespace, row: dict, data: bytes, flags: tuple[str, ...], work: Path):
    """`lle_census_native` on `data` instead of the backup program: `(wav, index row)`."""
    shutil.rmtree(work, ignore_errors=True)
    (work / "progs").mkdir(parents=True)
    # the binary extracts an entry only when its file is missing, so this one is rendered
    (work / "progs" / f"{row['slug']}.ns4p").write_bytes(data)
    (work / "only").write_text(row["entry"] + "\n")
    events = [f"{fc.NOTE_ON}:on:{fc.NOTE}:{fc.VELOCITY}", f"{fc.NOTE_OFF}:off:{fc.NOTE}"]
    cmd = [str(ns.bin / "lle_census_native"), str(ns.backup), str(work), "--ticks", str(fc.TICKS)]
    cmd += ["--jobs", "1", "--only-file", str(work / "only"), "--no-dry", *flags]
    for event in events:
        cmd += ["--event", event]
    subprocess.run(cmd, check=True, capture_output=True)
    wav = next(p for p in sorted((work / "native").glob("*.wet.wav")))
    return au.read_wav(wav), json.loads((work / "index.jsonl").read_text().splitlines()[0])


def measure(ns: argparse.Namespace, row: dict, index: int, out: Path) -> list[dict]:
    original = Path(row["program"]).read_bytes()
    sides: dict[str, list[np.ndarray]] = {"lle": []} | {k: [] for k in NATIVE}
    for unison in (None, 0):
        data = solo(original, index, unison)
        tag = f"{row['slug']}.{index}.{'stored' if unison is None else unison}"
        for side, flags in NATIVE.items():
            wav, job_row = native(ns, row, data, flags, out / f"{tag}.{side}")
            sides[side].append(wav)
        program = out / f"{tag}.ns4p"
        program.write_bytes(data)
        engines = [e for e in job_row["engines"] if e in ("synth", "sample")]
        job = dict(job_row, slug=tag, program=str(program), dry_program=str(program))
        job |= {"piano": None, "engines": engines}
        exe = (ns.bin / "lle_engine_run").resolve()
        result = fc.run_oracle(out, ns.lle_dir, exe, job, "dry")
        if result["rc"]:
            raise SystemExit(f"{tag}: {result.get('error')}")
        sides["lle"].append(au.read_wav(fc.paths(out, tag, "dry")[0]))
    return [row_of(row["slug"], index, side, *pair) for side, pair in sides.items()]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--layer", action="append", required=True, help="census slug:index (0..2)")
    ns = ap.parse_args(argv)
    index = {r["slug"]: r for r in map(json.loads, (ns.work / "index.jsonl").open())}
    out = ns.work.resolve() / "unison-level"
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    for item in ns.layer:
        slug, layer = item.rsplit(":", 1)
        rows += measure(ns, index[slug], int(layer), out)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    for r in rows:
        print(*r.values())
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
