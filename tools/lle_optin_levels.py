"""Level of opt-in switches against the LLE, program by program (flip validation).

Drives `lle_census_native` (dry: every effect off) once per option set and reports native minus
LLE of the held level in DAC terms. The LLE is run once per program: it does not depend on the
native options.

    python tools/lle_optin_levels.py organ|piano --bin target/release --lle-dir DIR \
        --backup BK.ns4b --entries FILE --work W --json out.json

`organ` renders organ-only copies and `lle_engine_run` under the firmware routing, with the
third-octave colour gap of `lle_census_audio`. `piano` takes programs whose only sound is piano
layer A and reads the SMP bus tap as `lle_piano_organ_balance.py` does (level only; the
`lle_engine_run` SMP port is assumed and its level is not used).

`W` holds vendor-derived programs and audio: keep it out of the repository (D20, D128).
Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
import subprocess
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_audio as audio
import lle_full_census as census
import lle_piano_organ_balance as balance
from organ_level_census import held_rms_db

#: Host word to DAC word, `fix(clip(2 x))`. VERIFIED (lle-amp-stage addendum 9).
DAC_DB = 20.0 * math.log10(2.0)

ORGAN_SETS = {
    "default": [],
    "default_pipe": ["--firmware-pipe-velocity"],
    "chain": ["--organ-level", "chain"],
    "chain_ops": [
        "--organ-level",
        "chain",
        "--firmware-pipe-velocity",
        "--firmware-b3-chain-swell",
    ],
    "chain_ops_proc": [
        "--organ-level",
        "chain",
        "--firmware-pipe-velocity",
        "--firmware-b3-chain-swell",
        "--b3-processor",
        "on",
        "--b3-scanner",
        "on",
    ],
    # the Farfisa firmware path: divider, processor and the generator's LFO, then without the LFO
    "farfisa_proc": ["--farfisa-processor", "on"],
    "farfisa_proc_no_lfo": ["--farfisa-processor", "on", "--farfisa-vibrato", "off"],
}
PIANO_SETS = {"default": [], "fx1": ["--firmware-piano-fx1"]}
#: Marks a program whose LLE run failed, so it is not counted as silent.
FAILED = {"failed": True}


def single_piano_a(row: dict) -> bool:
    """A program whose only sound is piano layer A (the bus tap reads that layer)."""
    return census.piano_only(row) and row["piano_layer"] == "A" and not row["piano_one_of_two"]


def claim_oracle(a) -> None:
    """Ties the finished LLE renders of the work directory to this runner and these images
    (`lle_full_census.claim_work`): a resume with another one stops."""
    exe = (a.bin / "lle_engine_run").resolve()
    census.claim_work(a.work / "default", census.oracle_stamp(a.lle_dir, exe))


def organ_reference(a, row: dict) -> dict | None:
    base = a.work / "default"
    if not census.done(base, row["slug"], "dry"):
        run = census.run_oracle(base, a.lle_dir, a.bin / "lle_engine_run", row, "dry")
        if run["rc"] != 0:
            return FAILED
    wav = census.paths(base, row["slug"], "dry")[0]
    if not wav.exists():
        return FAILED
    ref = audio.measure(audio.read_wav(wav))
    ref["level"] += DAC_DB
    return ref


def piano_reference(a, row: dict) -> dict | None:  # pragma: no cover - needs firmware
    """The SMP bus tap of the factory program, composed to the DAC (`lle_piano_organ_balance`):
    level only, so the colour gap is left out."""
    with zipfile.ZipFile(a.backup) as z:
        scratch = argparse.Namespace(**vars(a))
        scratch.work = a.work / "tap"
        got = balance.piano_rows(scratch, z, row["entry"])[0]
    return None if got["lle"] is None else {"level": got["lle"]}


def split_refs(refs: dict[str, dict | None]) -> tuple[list[str], list[str], list[str]]:
    """Program slugs as (measured, silent, failed)."""
    measured, silent, failed = [], [], []
    for slug, ref in refs.items():
        if ref is FAILED:
            failed.append(slug)
        elif ref is None or not math.isfinite(ref["level"]) or ref["level"] < -90:
            silent.append(slug)
        else:
            measured.append(slug)
    return measured, silent, failed


def gap_of(kind: str, native: Path, ref: dict) -> dict:
    """Native minus reference: the onset-aligned level for the piano (the balance convention),
    the census level and colour for the organ."""
    if kind == "piano":
        return {"level": round(float(held_rms_db(native.read_bytes()) - ref["level"]), 2)}
    gap = audio.compare(audio.measure(audio.read_wav(native)), ref)
    return {k: round(float(gap[k]), 2) for k in ("level", "colour")}


def summarize(rows: list[dict], names: list[str]) -> dict:
    """Median, mean absolute and worst level gap, and median colour, per option set."""
    out = {}
    for name in names:
        lv = [r[name]["level"] for r in rows if name in r]
        if not lv:
            continue
        out[name] = {
            "n": len(lv),
            "median": statistics.median(lv),
            "mean_abs": statistics.fmean(abs(v) for v in lv),
            "max_abs": max(abs(v) for v in lv),
            "within_1db": sum(abs(v) <= 1.0 for v in lv),
        }
        colours = [r[name]["colour"] for r in rows if name in r and "colour" in r[name]]
        if colours:
            out[name]["colour_median"] = statistics.median(colours)
    return out


def native_command(a, name: str, flags: list[str]) -> list[str]:
    cmd = census.native_command(
        a.bin / "lle_census_native", a.backup, a.work / name, a.jobs, a.entries
    )
    if a.kind == "organ":
        cmd.append("--organ-only")
    return cmd + flags


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("kind", choices=["organ", "piano"])
    for name in ("bin", "lle-dir", "backup", "entries", "work", "json"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    for name in ("images", "unpacked", "eeprom"):
        ap.add_argument(f"--{name}", type=Path, help="piano only, as in the balance tool")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--reuse", action="store_true", help="keep native renders already in W")
    a = ap.parse_args(argv)
    if a.kind == "piano":
        balance.VELOCITIES = (census.VELOCITY,)
        balance.PIANO_NATIVE = {}
    sets = ORGAN_SETS if a.kind == "organ" else PIANO_SETS
    for name, flags in sets.items():
        if a.reuse and (a.work / name / "index.jsonl").exists():
            continue
        subprocess.run(native_command(a, name, flags), check=True, capture_output=True)
    base = a.work / "default"
    index = [r for r in census.load_index(base) if "error" not in r]
    if a.kind == "piano":
        index = [r for r in index if single_piano_a(r)]
    if a.kind == "organ":
        claim_oracle(a)
    ref_of = piano_reference if a.kind == "piano" else organ_reference
    with ThreadPoolExecutor(a.jobs) as pool:
        refs = dict(zip([r["slug"] for r in index], pool.map(lambda r: ref_of(a, r), index)))
    measured, silent, failed = split_refs(refs)
    rows = []
    for slug in measured:
        out = {"program": slug}
        for name in sets:
            native = a.work / name / "native" / f"{slug}.dry.wav"
            if native.exists():
                out[name] = gap_of(a.kind, native, refs[slug])
        rows.append(out)
    summary = summarize(rows, list(sets))
    result = {"summary": summary, "silent": silent, "failed": failed, "rows": rows}
    a.json.write_text(json.dumps(result, indent=1) + "\n")
    print(json.dumps(summary, indent=1), f"\nsilent: {len(silent)}, failed: {len(failed)}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
