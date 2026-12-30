#!/usr/bin/env python3
"""Filter Drive steps of FM and WAVE, native against the LLE (`synth-pluck-drive-units.md` s7).

Takes a factory program of a finished `lle_full_census.py` work directory, mutes every layer but
synth A, sets its two Drive bits to 0..3 and renders each with every effect off: the oracle
(`lle_engine_run`, note 60) and `ns4 render-patch`. Per Drive step it records the level against
Drive 0 and the 2nd and 3rd harmonic against the 1st.

    export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
    uv run python tools/synth_drive_units.py --work W --lle-dir DIR --out X.csv \
        --program Bank_F__Dreamy_Syn_Tines --program Bank_B__Dyn_FM_Keys \
        --program Bank_B__FM_Cloud_Whl

`W` holds vendor programs and audio: keep it out of the repository. The CSV holds program names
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
import numpy as np

#: File bit of the 2 Drive bits of synth layer A: the two bits that change between `ns4 convert`
#: of the same program at Drive 0 and Drive 3.
DRIVE_BIT = 594 * 8 + 5
NATIVE_RATE = 48_000.0
#: Note 60.
F0 = 261.63
FFT = 1 << 17
FIELDS = ("program", "drive", "side", "level_over_d0_db", "h2_h1_db", "h3_h1_db")


def with_drive(data: bytes, drive: int) -> bytes:
    """`data` with synth layer A alone and its Filter Drive at `drive` (`0..=3`)."""
    data = lp.set_bits(data, DRIVE_BIT, 2, drive)
    return lp.isolate(data, "synth_a", lp.level_of(data, "synth_a"))


def stats(x: np.ndarray, rate: float) -> tuple[float, float, float]:
    """`(level dB, h2 - h1, h3 - h1)` of 50 to 250 ms after the sound starts."""
    mono = x.mean(axis=1)
    start = int(np.argmax(np.abs(mono) > 1e-4))
    seg = mono[start + int(0.05 * rate) : start + int(0.25 * rate)]
    spectrum = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), FFT))

    def harmonic(k: int) -> float:
        c = round(F0 * k * FFT / rate)
        return au.db(float(spectrum[c - 40 : c + 40].max()) ** 2)

    h1 = harmonic(1)
    return au.db(float(np.mean(seg**2))), harmonic(2) - h1, harmonic(3) - h1


def render(ns: argparse.Namespace, row: dict, drive: int, out: Path) -> dict:
    """`{side: stats}` of one program at one Drive step."""
    tag = f"{row['slug']}.d{drive}"
    program = out / f"{tag}.ns4p"
    program.write_bytes(with_drive(Path(row["dry_program"]).read_bytes(), drive))
    patched = dict(row, slug=tag, program=str(program), dry_program=str(program))
    exe = (ns.bin / "lle_engine_run").resolve()
    result = fc.run_oracle(out, ns.lle_dir, exe, patched, "dry")
    if result["rc"]:
        raise SystemExit(f"{tag}: {result.get('error')}")
    native = out / f"{tag}.native.wav"
    cmd = [str(ns.bin / "ns4"), "render-patch", str(program), "--note", str(fc.NOTE)]
    cmd += ["--velocity", str(fc.VELOCITY), "--frames", "25318", "--hold", "14468"]
    subprocess.run(cmd + ["--wav", str(native)], check=True, capture_output=True)
    return {
        "lle": stats(au.read_wav(fc.paths(out, tag, "dry")[0]), au.RATE),
        "native": stats(au.read_wav(native), NATIVE_RATE),
    }


def table(slug: str, steps: list[dict]) -> list[dict]:
    """CSV rows of one program from `render` of Drive 0..3."""
    rows = []
    for drive, step in enumerate(steps):
        for side, (level, h2, h3) in step.items():
            values = (slug, drive, side, level - steps[0][side][0], h2, h3)
            cells = [f"{v:.1f}" if isinstance(v, float) else v for v in values]
            rows.append(dict(zip(FIELDS, cells, strict=True)))
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--program", action="append", required=True, help="census slug")
    ns = ap.parse_args(argv)
    index = {r["slug"]: r for r in map(json.loads, (ns.work / "index.jsonl").open())}
    rows = []
    for slug in ns.program:
        out = ns.work.resolve() / "drive" / slug
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir(parents=True)
        rows += table(slug, [render(ns, index[slug], d, out) for d in range(4)])
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(f"{len(rows)} rows written to {ns.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
