#!/usr/bin/env python3
"""What the filter does on each synth layer of a factory program, native against the LLE.

For a program of a finished `lle_full_census.py` work directory it solos every synth layer whose
filter is on, switches its effects off and renders it with the filter on and off, on the oracle
and with `ns4 render-patch` (default and `--legacy-synth-fw-cutoff`). The filter's response is the
third-octave spectrum with it on minus off; the figure is the rms difference of that response from
the oracle's, over the bands the unfiltered layer has. Level and timbre of the source cancel, so
the figure judges the filter port alone. Sample layers are skipped: `render-patch` loads no sample.

    export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
    uv run python tools/synth_filter_layer_response.py --work W --lle-dir DIR --out X.csv \
        --program Bank_D__Hera_Pad_Whl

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
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_audio as au
import lle_full_census as fc
import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np

NATIVE_RATE = 48_000.0
#: Seconds after the onset: the held part of the census note.
WINDOW = (0.02, 0.32)
#: Third-octave centres, Hz.
BANDS = 31.25 * 2.0 ** (np.arange(28) / 3.0)
#: Bands of the unfiltered layer this far under its strongest are not compared.
RANGE_DB = 40.0
FFT = 1 << 16
VARIANTS = {"default": (), "legacy": ("--legacy-synth-fw-cutoff",)}
LAYERS = ("synth_a", "synth_b", "synth_c")
FIELDS = ("program", "layer", "filter", "variant", "error_db", "level_error_db")


def layer_fields(data: bytes, index: int) -> dict[str, int]:
    return sf.read_layer_fields(sf.synth_payload_from_ns4p(data), index)


def solo(data: bytes, index: int, filter_on: bool) -> bytes:
    """`data` with synth layer `index` alone, effects off, its filter on or off."""
    name = LAYERS[index]
    bit = sf.NS4P_SYNTH_OFFSET * 8 + sf.SOUND_BASES[index] + sf.BY_NAME["filter_on"].offset
    data = lp.set_bits(data, bit, 1, int(filter_on))
    data = lp.fx_off(data, name)
    return lp.isolate(data, name, lp.level_of(data, name))


def filtered_layers(data: bytes) -> list[int]:
    """Oscillator layers that sound and have their filter on."""
    out = []
    for i, name in enumerate(LAYERS):
        fields = layer_fields(data, i)
        if lp.level_of(data, name) and fields["filter_on"] and fields["is_osc_mode"]:
            out.append(i)
    return out


def bands(x: np.ndarray, rate: float) -> np.ndarray:
    """Third-octave power in dB of the held part, both channels."""
    mono = x.mean(axis=1)
    loud = np.abs(mono) > 1e-5
    n = int((WINDOW[1] - WINDOW[0]) * rate)
    start = (int(np.argmax(loud)) if loud.any() else 0) + int(WINDOW[0] * rate)
    seg = np.zeros(n)
    part = mono[start : start + n]
    seg[: len(part)] = part
    window = np.hanning(n)
    power = np.abs(np.fft.rfft(seg * window, FFT)) ** 2 / float((window**2).sum())
    freq = np.fft.rfftfreq(FFT, 1.0 / rate)
    edges = 2.0 ** (1.0 / 6.0)
    return np.array(
        [au.db(float(power[(freq >= f / edges) & (freq < f * edges)].sum()) / FFT) for f in BANDS]
    )


def response_error(on: np.ndarray, off: np.ndarray, want_on: np.ndarray, want_off: np.ndarray):
    """`(rms dB, overall level dB)` of the native filter response minus the oracle's."""
    keep = want_off > want_off.max() - RANGE_DB
    # a band the filter removes is compared down to the same floor on both sides
    floor = -RANGE_DB
    got = np.maximum(on[keep] - off[keep], floor)
    want = np.maximum(want_on[keep] - want_off[keep], floor)
    total = lambda s: 10.0 * np.log10(float((10.0 ** (s[keep] / 10.0)).sum()) + 1e-30)  # noqa: E731
    level = (total(on) - total(off)) - (total(want_on) - total(want_off))
    return float(np.sqrt(np.mean((got - want) ** 2))), float(level)


def render_oracle(ns: argparse.Namespace, row: dict, tag: str, program: Path, out: Path) -> Path:
    engines = [e for e in row["engines"] if e in ("synth", "sample")]
    job = dict(row, slug=tag, program=str(program), dry_program=str(program))
    job |= {"engines": engines, "piano": None}
    exe = (ns.bin / "lle_engine_run").resolve()
    result = fc.run_oracle(out, ns.lle_dir, exe, job, "dry")
    if result["rc"]:
        raise SystemExit(f"{tag}: {result.get('error')}")
    return fc.paths(out, tag, "dry")[0]


def render_native(ns: argparse.Namespace, program: Path, flags: tuple[str, ...], wav: Path) -> Path:
    cmd = [str(ns.bin / "ns4"), "render-patch", str(program), "--note", str(fc.NOTE)]
    cmd += ["--velocity", str(fc.VELOCITY), "--frames", "25318", "--hold", "16000"]
    subprocess.run(cmd + ["--wav", str(wav), *flags], check=True, capture_output=True)
    return wav


def one_layer(ns: argparse.Namespace, row: dict, index: int, out: Path) -> list[dict]:
    data = Path(row["dry_program"]).read_bytes()
    oracle, native = {}, {}
    for on in (True, False):
        tag = f"{row['slug']}.{LAYERS[index]}.{int(on)}"
        program = out / f"{tag}.ns4p"
        program.write_bytes(solo(data, index, on))
        oracle[on] = bands(au.read_wav(render_oracle(ns, row, tag, program, out)), au.RATE)
        for name, flags in VARIANTS.items():
            wav = render_native(ns, program, flags, out / f"{tag}.{name}.wav")
            native[on, name] = bands(au.read_wav(wav), NATIVE_RATE)
    rows = []
    kind = layer_fields(data, index)["filter_type"]
    for name in VARIANTS:
        error, level = response_error(
            native[True, name], native[False, name], oracle[True], oracle[False]
        )
        values = (row["slug"], LAYERS[index], kind, name, f"{error:.1f}", f"{level:.1f}")
        rows.append(dict(zip(FIELDS, values, strict=True)))
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--program", action="append", required=True, help="census slug")
    ns = ap.parse_args(argv)
    index = {r["slug"]: r for r in map(json.loads, (ns.work / "index.jsonl").open())}
    out = ns.work.resolve() / "layer-response"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    todo = [
        (index[s], i)
        for s in ns.program
        for i in filtered_layers(Path(index[s]["dry_program"]).read_bytes())
    ]
    with ThreadPoolExecutor(ns.jobs) as pool:
        rows = [r for part in pool.map(lambda j: one_layer(ns, *j, out), todo) for r in part]
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    for r in rows:
        print(*r.values())
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
