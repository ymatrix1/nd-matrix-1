#!/usr/bin/env python3
"""The four synth filter gaps of the census, native against the LLE on one patched program.

`synth.filter.cutoff`, `.env_amount`, `.drive` and `.lp_hp` (`feature-gap-census.md`). Takes a
factory program of a finished `lle_full_census.py` work directory, mutes every layer but synth A,
makes it a plain pure square (no unison, LFO, vibrato, velocity or effects) and sets one filter
setting per case. Both sides render note 48: the oracle (`lle_engine_run`) and `ns4 render-patch`
with the default and with each switch of the gap. A case's figure is the rms difference in dB of
the harmonics, each relative to the same side's filter-off render, so level counts and the
oscillator does not.

    export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
    uv run python tools/synth_filter_lle_check.py --work W --lle-dir DIR --out X.csv

`--list-programs BACKUP --out names.txt` instead writes the factory programs that use one of the
four gaps (a sounding synth layer with its filter on), for `lle_full_census.py --only-file`.

`W` holds vendor programs and audio: keep it out of the repository. The CSV holds case names and
derived numbers only.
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
from typing import NamedTuple

import lle_census_audio as au
import lle_full_census as fc
import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np
import program_gaps as pg
import program_sweep as ps

NOTE = 48
VELOCITY = 100
BASE_SLUG = "Bank_A__Smooth_Lead"
NATIVE_RATE = 48_000.0
FFT = 1 << 17
#: Analysis window, seconds after the onset. The filter envelope holds its peak here.
WINDOW = (0.08, 0.18)
TOP_HZ = 5_000.0
#: Harmonics this far under the filter-off fundamental are noise on both sides.
FLOOR_DB = -50.0

#: Sound-block fields outside `ns4_synth_fields.FIELDS`: offset and width, as
#: `crates/nord-core/src/cbin/synth_preset.rs` reads them.
EXTRA = {
    "lfo_amount": (164, 7),
    "cutoff": (221, 7),
    "resonance": (252, 7),
    "kb_track": (283, 2),
    "drive": (285, 2),
    "env_amount": (287, 7),
}
#: Raw `filter_type` values (`cbin/synth_raw.rs`).
TYPES = {"LP12": 0, "LP24": 1, "Ladder24": 2, "LPHP": 3, "BandPass": 4, "HighPass": 5}

#: A plain pure square with the filter on and nothing moving.
PLAIN = {
    "is_osc_mode": 1,
    "octave": 0,
    "vibrato_amount": 0,
    "mono": 0,
    "legato": 0,
    "glide": 0,
    "unison": 0,
    "osc_type": 0,
    "osc_category": 0,
    "osc_wave": 3,
    "pitch_fine": 0,
    "pitch_coarse": 0,
    "osc_env_amt": 0,
    "lfo_amount": 0,
    "amp_env_attack": 0,
    "amp_env_decay": 127,
    "amp_env_velocity": 0,
    "filter_env_attack": 0,
    "filter_env_decay": 127,
    "filter_velocity": 0,
    "filter_on": 1,
    "cutoff": 76,
    "resonance": 0,
    "kb_track": 0,
    "drive": 0,
    "env_amount": 0,
}

LEGACY = ("--legacy-synth-fw-cutoff",)
# The default cutoff path (D2160) overrides both laws, so they opt out of it first.
FW_ENV = LEGACY + ("--synth-fw-env-law",)
LAW = LEGACY + ("--synth-filter-law", "1.0", "--synth-knob-words")
#: Gap id to its native variants; `default` is what a user hears today.
VARIANTS: dict[str, dict[str, tuple[str, ...]]] = {
    # `legacy-cutoff` is the fitted path, the default until D2160
    "cutoff": {"default": (), "legacy-cutoff": LEGACY, "law": LAW},
    "env_amount": {
        "default": (),
        "fw-env-law": FW_ENV,
        "law+env": LAW + FW_ENV,
        "legacy-cutoff": LEGACY,
    },
    # `law` takes the fitted cutoff factors out, so that the stage is judged alone.
    "drive": {
        "default": (),
        "legacy": ("--legacy-synth-filter-drive",),
        "law": LAW,
        "law+legacy": LAW + ("--legacy-synth-filter-drive",),
    },
    "lp_hp": {"default": (), "legacy": ("--legacy-synth-stage3",)},
}
FIELDS = ("gap", "filter", "cutoff", "resonance", "env_amount", "drive", "variant", "error_db")


class Case(NamedTuple):
    gap: str
    filter: str
    cutoff: int
    resonance: int = 0
    env_amount: int = 0
    drive: int = 0

    @property
    def slug(self) -> str:
        return "_".join(str(v) for v in self)


#: The reference every other case is divided by.
REFERENCE = Case("reference", "off", 76)


def cases() -> list[Case]:
    types = [t for t in TYPES if t != "LPHP"]
    out = [Case("cutoff", t, k) for t in types for k in (52, 76, 100)]
    out += [
        Case("env_amount", t, 28, env_amount=a)
        for t in types
        if t != "Ladder24"
        for a in (32, 64, 89)
    ]
    out += [Case("drive", t, 76, drive=d) for t in types for d in (1, 2, 3)]
    out += [Case("lp_hp", "LPHP", k, resonance=r) for k in (59, 75, 91) for r in (0, 64, 127)]
    return out


def set_field(data: bytes, name: str, value: int) -> bytes:
    """`data` with synth layer A's field `name` set; the header CRC is left to the caller."""
    if name in EXTRA:
        block, (offset, width) = "sound", EXTRA[name]
    else:
        field = sf.BY_NAME[name]
        block, offset, width = field.block, field.offset, field.width
    base = (sf.LAYER_BASES if block == "layer" else sf.SOUND_BASES)[0]
    bit = sf.NS4P_SYNTH_OFFSET * 8 + base + offset
    return lp.set_bits(data, bit, width, value & ((1 << width) - 1))


def patched(data: bytes, case: Case) -> bytes:
    """The program of `case`: synth layer A alone, effects off."""
    values = dict(PLAIN, cutoff=case.cutoff, resonance=case.resonance)
    values |= {"env_amount": case.env_amount, "drive": case.drive}
    if case.filter == "off":
        values["filter_on"] = 0
    else:
        values["filter_type"] = TYPES[case.filter]
    for name, value in values.items():
        data = set_field(data, name, value)
    data = lp.fx_off(data, "synth_a")
    return lp.isolate(data, "synth_a", 100)


def window(x: np.ndarray, rate: float) -> np.ndarray:
    mono = x.mean(axis=1)
    loud = np.abs(mono) > 1e-4
    if not loud.any():
        return np.zeros(int((WINDOW[1] - WINDOW[0]) * rate))
    start = int(np.argmax(loud))
    return mono[start + int(WINDOW[0] * rate) : start + int(WINDOW[1] * rate)]


def spectrum(x: np.ndarray, rate: float) -> np.ndarray:
    seg = window(x, rate)
    return np.abs(np.fft.rfft(seg * np.hanning(len(seg)), FFT)) / max(np.hanning(len(seg)).sum(), 1)


def fundamental(spec: np.ndarray, rate: float) -> float:
    """The lowest strong peak between 40 and 600 Hz (the program may transpose the note)."""
    lo, hi = int(40 * FFT / rate), int(600 * FFT / rate)
    band = spec[lo:hi]
    first = lo + int(np.argmax(band > 0.3 * band.max()))
    width = int(20 * FFT / rate)
    return float(first + np.argmax(spec[first : first + width])) * rate / FFT


def harmonics(spec: np.ndarray, rate: float, f0: float) -> np.ndarray:
    """Level in dB of every harmonic of `f0` below `TOP_HZ`."""
    half = int(0.3 * f0 * FFT / rate)
    out = []
    for k in range(1, int(TOP_HZ // f0) + 1):
        c = round(f0 * k * FFT / rate)
        out.append(au.db(float(spec[c - half : c + half + 1].max()) ** 2))
    return np.array(out)


def response(filtered: np.ndarray, reference: np.ndarray) -> np.ndarray:
    """Each harmonic against the filter-off render; a harmonic the reference lacks (the even ones
    of a square) is taken against its fundamental. Floored at `FLOOR_DB`."""
    n = min(len(filtered), len(reference))
    ref = np.where(reference[:n] > reference[0] + FLOOR_DB, reference[:n], reference[0])
    return np.maximum(filtered[:n] - ref, FLOOR_DB)


def error_db(native: np.ndarray, lle: np.ndarray) -> float:
    """Rms dB over the harmonics at least one side has above the floor; 0 when neither has one."""
    n = min(len(native), len(lle))
    a, b = native[:n], lle[:n]
    keep = (a > FLOOR_DB) | (b > FLOOR_DB)
    return float(np.sqrt(np.mean((a[keep] - b[keep]) ** 2))) if keep.any() else 0.0


def render_lle(ns: argparse.Namespace, row: dict, case: Case, out: Path) -> Path:
    program = out / f"{case.slug}.ns4p"
    program.write_bytes(patched(Path(row["dry_program"]).read_bytes(), case))
    job = dict(row, slug=case.slug, program=str(program), dry_program=str(program))
    exe = (ns.bin / "lle_engine_run").resolve()
    script = [f"{fc.NOTE_ON}:on:{NOTE}:{VELOCITY}", f"{fc.NOTE_OFF}:off:{NOTE}"]
    job["engines"] = ["synth"]
    result = fc.run_oracle(out, ns.lle_dir, exe, job, "dry", script=script)
    if result["rc"]:
        raise SystemExit(f"{case.slug}: {result.get('error')}")
    return fc.paths(out, case.slug, "dry")[0]


def render_native(ns: argparse.Namespace, case: Case, name: str, out: Path) -> Path:
    wav = out / f"{case.slug}.{name}.wav"
    cmd = [str(ns.bin / "ns4"), "render-patch", str(out / f"{case.slug}.ns4p")]
    cmd += ["--note", str(NOTE), "--velocity", str(VELOCITY), "--frames", "14400"]
    cmd += ["--hold", "14400", "--wav", str(wav)]
    flags = VARIANTS.get(case.gap, {"default": ()})[name]
    subprocess.run(cmd + list(flags), check=True, capture_output=True)
    return wav


def measure(wav: Path, rate: float, f0: float) -> np.ndarray:
    return harmonics(spectrum(au.read_wav(wav), rate), rate, f0)


def rows_of(case: Case, errors: dict[str, float]) -> list[dict]:
    head = case._asdict()
    return [dict(head, variant=k, error_db=f"{v:.1f}") for k, v in errors.items()]


def run(ns: argparse.Namespace, row: dict, out: Path) -> list[dict]:
    todo = [REFERENCE, *cases()]
    with ThreadPoolExecutor(ns.jobs) as pool:
        lle = dict(zip(todo, pool.map(lambda c: render_lle(ns, row, c, out), todo), strict=True))
    f0 = fundamental(spectrum(au.read_wav(lle[REFERENCE]), au.RATE), au.RATE)
    native_f0 = fundamental(
        spectrum(au.read_wav(render_native(ns, REFERENCE, "default", out)), NATIVE_RATE),
        NATIVE_RATE,
    )
    if abs(native_f0 / f0 - 1) > 0.03:
        raise SystemExit(f"native plays {native_f0:.1f} Hz, the oracle {f0:.1f} Hz")
    lle_ref = measure(lle[REFERENCE], au.RATE, f0)
    rows: list[dict] = []
    for case in todo[1:]:
        want = response(measure(lle[case], au.RATE, f0), lle_ref)
        errors = {}
        for name, flags in VARIANTS[case.gap].items():
            ref = out / f"reference.{name}.wav"
            if not ref.exists():
                wav = out / f"{REFERENCE.slug}.{name}.wav"
                cmd = [str(ns.bin / "ns4"), "render-patch", str(out / f"{REFERENCE.slug}.ns4p")]
                cmd += ["--note", str(NOTE), "--velocity", str(VELOCITY), "--frames", "14400"]
                cmd += ["--hold", "14400", "--wav", str(wav), *flags]
                subprocess.run(cmd, check=True, capture_output=True)
                shutil.copyfile(wav, ref)
            got = measure(render_native(ns, case, name, out), NATIVE_RATE, f0)
            errors[name] = error_db(response(got, measure(ref, NATIVE_RATE, f0)), want)
        for name in VARIANTS[case.gap]:
            (out / f"reference.{name}.wav").unlink()
        rows += rows_of(case, errors)
    return rows


def programs_with_gaps(records: list[dict]) -> list[str]:
    """Backup entries of the `program_sweep` records with a sounding synth layer whose filter is
    on. Every program of the four gaps is one of them."""
    return sorted(
        r["entry"]
        for r in records
        if any(area == "synth" and ctx["s"]["filter_on"] for area, ctx in pg.units(r))
    )


def summary(rows: list[dict]) -> str:
    """Median and worst error per gap and variant."""
    groups: dict[tuple[str, str], list[float]] = {}
    for r in rows:
        groups.setdefault((r["gap"], r["variant"]), []).append(float(r["error_db"]))
    lines = ["gap variant median_db max_db cases"]
    for (gap, variant), v in groups.items():
        lines.append(f"{gap} {variant} {np.median(v):.1f} {max(v):.1f} {len(v)}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, help="a finished census work directory")
    ap.add_argument("--lle-dir", type=Path)
    ap.add_argument("--list-programs", type=Path, metavar="BACKUP")
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ns = ap.parse_args(argv)
    if ns.list_programs:
        # the census rules read the decoded program, not the audio: a short render is enough
        names = programs_with_gaps(ps.run_chunked(ns.list_programs, ["--frames", "480"], 16))
        ns.out.write_text("".join(f"{n}\n" for n in names))
        print(f"{len(names)} programs written to {ns.out}")
        return 0
    if not (ns.work and ns.lle_dir):
        ap.error("give --work and --lle-dir, or --list-programs")
    index = {r["slug"]: r for r in map(json.loads, (ns.work / "index.jsonl").open())}
    out = ns.work.resolve() / "filter-check"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    rows = run(ns, index[BASE_SLUG], out)
    with ns.out.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    print(summary(rows))
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
