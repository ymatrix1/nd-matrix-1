#!/usr/bin/env python3
"""Is the synth filter why a program is far under the LLE? (bean `ns4-vxq7`)

For the programs of a `lle_full_census.py` work directory, renders the effects-off program on both
sides as stored and with the synth filter off on layers A, B and C, and natively with the
`--synth-fw-cutoff` and `--synth-filter-drive` opt-ins, `--synth-lfo-unipolar`, `--synth-stage3`,
the four switches of D1595 and those four with the chip cutoff and envelope laws. Levels are the
census held level (`lle_census_audio.measure`) on the census note timing.

    uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b \\
        --only-file names.txt
    uv run python tools/quiet_filter_ablation.py --work W --lle-dir DIR \\
        --out docs/research/data/quiet-filter-ablation.csv

`rel_db` is native minus LLE minus the census median of that gap over firmware-routed programs
(`data/census-2026-12-24.csv`), so 0 is as loud as the typical program. `W` holds vendor-derived
files: keep it out of the repository (D20).
"""

from __future__ import annotations

import argparse
import csv
import subprocess
from pathlib import Path

import lle_census_audio as au
import lle_full_census as fc
import numpy as np
import sample_follow_check as sfc

# EMPIRICAL: median `dry_level` of the `fw` rows of `data/census-2026-12-24.csv` (293 programs).
CENSUS_MEDIAN_DB = 10.7
# Sound blocks of synth layers A, B and C inside the synth section (`cbin/synth_preset.rs`); the
# section starts at byte 48 + 327 and the filter enable is bit 340 of a sound block.
SOUND_BLOCKS, FILTER_ON = (1472, 1856, 2240), 340
for _n, _sound in enumerate(SOUND_BLOCKS):
    sfc.FIELDS[f"filter_on_{_n}"] = ((48 + 327) * 8 + _sound + FILTER_ON, 1)
# The four switches of decision D1595 (pull request 1595), opt-in until it merges.
D1595 = ["--synth-lfo-unipolar", "--synth-stage3", "--synth-filter-drive", "--synth-fw-fm"]
NATIVE_FLAGS = {
    "stored": [],
    # the firmware cutoff path is the default since D2160; these two name its opt-out
    "legacy-cutoff+drive": ["--legacy-synth-fw-cutoff", "--synth-filter-drive"],
    "legacy-cutoff": ["--legacy-synth-fw-cutoff"],
    "drive": ["--synth-filter-drive"],
    "lfo-unipolar": ["--synth-lfo-unipolar"],
    "stage3": ["--synth-stage3"],
    "d1595": D1595,
    "d1595+law+env": [
        *D1595,
        "--legacy-synth-fw-cutoff",
        "--synth-filter-law",
        "1.0",
        "--synth-fw-env-law",
    ],
    "filter-off": [],
}
# `render-patch` plays at frame 0; the census note is on at tick 1500 and off at 9500 of 24 kHz.
LEAD, HOLD, FRAMES = 3_000, 16_000, 25_000
FIELDS = ["program", "variant", "lle_db", "native_db", "rel_db"]


def filter_off(program: bytes) -> bytes:
    return sfc.patch(program, **{f"filter_on_{n}": 0 for n in range(len(SOUND_BLOCKS))})


def row_of(slug: str, variant: str, lle: float, native: float) -> dict[str, str]:
    return {
        "program": slug.replace("__", "/").replace("_", " "),
        "variant": variant,
        "lle_db": f"{lle:.1f}",
        "native_db": f"{native:.1f}",
        "rel_db": f"{native - lle - CENSUS_MEDIAN_DB:.1f}",
    }


def with_lead(x: np.ndarray) -> np.ndarray:
    return np.concatenate([np.zeros((LEAD, *x.shape[1:]), x.dtype), x])


def native_level(ns4: Path, program: Path, flags: list[str], wav: Path) -> float:
    cmd = [str(ns4), "render-patch", str(program), "--note", "60", "--velocity", "100"]
    cmd += ["--frames", str(FRAMES), "--hold", str(HOLD), "--wav", str(wav), *flags]
    subprocess.run(cmd, check=True, capture_output=True)  # noqa: S603
    return au.measure(with_lead(au.read_wav(wav)))["level"]


def lle_level(work: Path, lle_dir: Path, exe: Path, row: dict, program: Path, tag: str) -> float:
    result = fc.run_oracle(work, lle_dir, exe, dict(row, dry_program=str(program)), "dry", tag=tag)
    if result["rc"] != 0:
        raise SystemExit(f"{row['slug']}: {result.get('error')}")
    return au.measure(au.read_wav(fc.paths(work, row["slug"], "dry" + tag)[0]))["level"]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware and bank
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    work, lle_dir = ns.work.resolve(), ns.lle_dir.resolve()
    exe = (ns.bin / "lle_engine_run").resolve()
    rows = []
    for row in fc.load_index(work):
        stored = Path(row["dry_program"])
        off = work / f"{row['slug']}.filter-off.ns4p"
        off.write_bytes(filter_off(stored.read_bytes()))
        lle = {
            False: lle_level(work, lle_dir, exe, row, stored, "-abl"),
            True: lle_level(work, lle_dir, exe, row, off, "-ablfoff"),
        }
        for variant, flags in NATIVE_FLAGS.items():
            program = off if variant == "filter-off" else stored
            native = native_level(ns.bin / "ns4", program, flags, work / "abl.wav")
            rows.append(row_of(row["slug"], variant, lle[variant == "filter-off"], native))
            print(rows[-1], flush=True)
    with ns.out.open("w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
