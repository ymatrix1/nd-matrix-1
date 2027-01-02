#!/usr/bin/env python3
"""Which opt-in switch of the native engine closes most of the full-sound census gap?

Renders the native wet side of a finished census (`lle_full_census.py`) once per switch and
measures it against the same oracle renders, so it costs no oracle time. Only the metric gaps
are kept; the audio is deleted after each switch.

    uv run python tools/lle_census_variants.py --work W --backup BK.ns4b --out X.csv [--only NAME]

Run it in the environment of the census (`NS4_WAVE_TABLES` turns defaults on): it first renders
with no switch and stops unless that gives the census audio back, so a row holds one switch only.
`--wave-tables` then moves the baseline to the engine with the user's OS update file.

One CSV row per (switch, program) the switch changes, `status` `ok`; a program whose render is
`missing` or `silent` gets a row without gaps. Gaps are native minus oracle; `level` is relative
to the median dry gap of the oracle configuration, as in the census.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

import lle_census_audio as au
import lle_census_metrics as cm
import lle_full_census as fc

#: Name to the engine flags of `lle_census_native`.
SWITCHES: dict[str, list[str]] = {
    name: [f"--{name}"]
    for name in (
        "synth-filter-2f synth-knob-words synth-fm-unison synth-fixed-osc-ctrl "
        "synth-osc-ctrl-env-velocity synth-octave-limit synth-arp-range-law "
        "synth-arp-accent-law synth-glide-law synth-fw-voice-pool synth-stage-unison "
        "synth-unison-weights "
        "synth-fw-env-law synth-fw-adr-law "
        "synth-settled-rates synth-filter-gain synth-fw-filter "
        "synth-noise-row-oracle synth-sustain-pedal synth-fw-cutoff synth-fw-osc-ctrl "
        "synth-arp-step-law synth-mono-return-law synth-vibrato-law synth-fw-shape "
        "synth-fw-lfo-gen synth-pure-waves synth-unison-sync "
        "synth-osc-env-linear-attack "
        "fx-synth-cab fx-delay-fb-flam sample-deemphasis program-fx-global program-performance "
        "firmware-piano-bus piano-slew-fw "
        "firmware-piano-dyn-comp piano-keyup-fw piano-unison-fw piano-stream-edges "
        "firmware-piano-timbre firmware-piano-string-res firmware-piano-chain piano-smp-ring "
        "piano-type-gating firmware-master-stage firmware-swell-law firmware-bend-law "
        "fx-defaults-firmware firmware-all"
    ).split()
}
# On by default, so the census ablates them with their opt-outs.
SWITCHES |= {
    f"legacy-synth-{n}": [f"--legacy-synth-{n}"]
    for n in "stage3 lfo-unipolar filter-drive fw-fm".split()
}
SWITCHES["legacy-piano-shaped-release"] = ["--legacy-piano-shaped-release"]
SWITCHES |= {
    # `audio-remaining.md` s1 row 1 (the set of 6) and the five of pull request 1595
    "synth-set6": [
        f"--synth-{n}"
        for n in "fw-fm unison-sync filter-drive fw-cutoff lfo-unipolar stage3".split()
    ],
    "synth-set5": [
        f"--synth-{n}" for n in "fw-fm unison-sync filter-drive lfo-unipolar stage3".split()
    ],
    # opt-outs of D1486 (a default, so a gap they close argues against the default)
    "legacy-piano-fx1": ["--legacy-piano-fx1"],
    "legacy-organ": [f"--legacy-{n}" for n in "organ-level pipe-velocity b3-chain-swell".split()],
    # diagnostic only, not flip candidates
    "synth-p-oracle": ["--synth-p", "oracle"],
    "synth-p-verified": ["--synth-p", "verified"],
    "sample-unison-fw": ["--sample-unison-fw"],
    "sample-octave-slots-fw": ["--sample-octave-slots-fw"],
    # the switches that each gained on their own, together
    "synth-combo": [
        f"--synth-{n}" for n in "filter-gain unison-weights fw-env-law knob-words".split()
    ],
    "synth-combo-cutoff": [
        f"--synth-{n}"
        for n in ("filter-gain unison-weights fw-env-law knob-words fw-cutoff".split())
    ],
    "b3-processor": ["--b3-processor", "on"],
    "b3-scanner": ["--b3-scanner", "on"],
    "pipe2-wave": ["--pipe2-wave", "on"],
    # the organ options of `organ-dry-gap-by-model.md`, together
    "organ-b3-combo": ["--b3-processor", "on", "--b3-scanner", "on"],
    "organ-farfisa": ["--tone-source", "farfisa", "--farfisa-processor", "on"],
    "b3-percussion-gain": ["--b3-percussion-gain", "on"],
    "b3-percussion-envelope": ["--b3-percussion-envelope", "on"],
    "b3-tail": ["--b3-tail", "on"],
    "b3-bass-processor": ["--b3-bass-processor", "on"],
    "farfisa-processor": ["--farfisa-processor", "on"],
    "vox-key-queue": ["--vox-key-queue", "on"],
    "vox-vibrato-program": ["--vox-vibrato-program", "on"],
    "organ-key-click": ["--organ-key-click", "on"],
    "organ-level-firmware": ["--organ-level", "firmware"],
    "organ-tone-firmware": ["--tone-source", "firmware"],
    "leslie-firmware": ["--leslie", "firmware"],
}
#: A gap that moves by less than this (dB) on every metric counts as unchanged.
MOVED_DB = 0.3
METRICS = ("level", "colour", "tail", "width")
FIELDS = ["switch", "slug", "status"] + [f"{s}_{m}" for s in ("base", "new") for m in METRICS]


def gaps(native: Path, oracle: dict, median: float) -> dict | None:
    m = au.measure(au.read_wav(native))
    if au.silent(m):
        return None
    g = au.compare(m, oracle)
    g["level"] -= median
    return {k: g[k] for k in METRICS}


def baselines(work: Path, rows: list[dict]) -> dict[str, dict]:
    """Per program with a sounding oracle: its oracle measure, default gaps and WAV hash."""
    measured = [cm.measure_row(work, r) for r in rows]
    med = cm.medians(measured)
    out = {}
    for row, m in zip(rows, measured):
        if m["status"] != "ok":
            continue
        wav = work / "native" / f"{row['slug']}.{fc.native_variant(row, 'wet')}.wav"
        oracle = au.measure(au.read_wav(fc.paths(work, row["slug"], "wet")[0]))
        median = med.get(m["config"], 0.0)
        out[row["slug"]] = {
            "row": row,
            "oracle": oracle,
            "median": median,
            "name": wav.name,
            "hash": hashlib.sha256(wav.read_bytes()).digest(),
            "gaps": gaps(wav, oracle, median),
        }
    return out


def moved(base: dict, new: dict) -> bool:
    return any(abs(base[m] - new[m]) >= MOVED_DB for m in METRICS)


def engines_of(name: str) -> set[str]:
    """Engines whose programs switch `name` can change; empty means every program."""
    name = name.removeprefix("legacy-")
    if name.startswith("synth-"):
        return {"synth", "sample"}
    if name.startswith("sample-"):
        return {"sample"}
    if name.startswith(("piano-", "firmware-piano-")):
        return {"piano"}
    if name.startswith(("b3-", "vox-", "organ-", "farfisa-", "leslie-", "pipe2-")):
        return {"organ"}
    return set()


def programs_of(name: str, base: dict[str, dict]) -> dict[str, dict]:
    want = engines_of(name)
    return {k: b for k, b in base.items() if not want or want & set(b["row"]["engines"])}


def render(ns: argparse.Namespace, name: str, flags: list[str], base: dict[str, dict]) -> Path:
    """The native wet renders of `base` with `flags`, in the caller's environment."""
    out = ns.work / "var" / name
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    # the extracted sounds are the same for every switch
    (out / "sounds").symlink_to((ns.work / "sounds").resolve())
    only = out / "only.txt"
    only.write_text("".join(f"{b['row']['entry']}\n" for b in base.values()))
    cmd = fc.native_command(ns.bin / "lle_census_native", ns.backup, out, ns.jobs, only)
    try:
        subprocess.run(cmd + ["--no-dry"] + flags, check=True, capture_output=True)
    except subprocess.CalledProcessError:
        shutil.rmtree(out, ignore_errors=True)
        raise
    return out


def differs(wav: Path, base: dict) -> bool:
    return not wav.exists() or hashlib.sha256(wav.read_bytes()).digest() != base["hash"]


def check_baseline(ns: argparse.Namespace, base: dict[str, dict]) -> None:
    """Stops unless the engine without a switch still gives the census audio."""
    out = render(ns, "no-switch", [], base)
    changed = [s for s, b in base.items() if differs(out / "native" / b["name"], b)]
    shutil.rmtree(out)
    if changed:
        raise SystemExit(
            f"{len(changed)} programs differ from the census without any switch "
            f"(first: {changed[0]}): rebuilt binary or another NS4_WAVE_TABLES"
        )


def compare_render(name: str, slug: str, wav: Path, base: dict) -> dict | None:
    """The CSV row of one program, `None` when the switch leaves it as it was."""
    if not differs(wav, base):
        return None
    row = {"switch": name, "slug": slug}
    if not wav.exists():
        return row | {"status": "missing"}
    new = gaps(wav, base["oracle"], base["median"])
    if new is None:
        return row | {"status": "silent"}
    if base["gaps"] is None or not moved(base["gaps"], new):
        return None
    row["status"] = "ok"
    row |= {f"base_{m}": f"{base['gaps'][m]:.1f}" for m in METRICS}
    return row | {f"new_{m}": f"{new[m]:.1f}" for m in METRICS}


def rebase(ns: argparse.Namespace, base: dict[str, dict]) -> list[dict]:
    """Takes the no-switch render in this environment (`--wave-tables`) as the new baseline of
    `base`; returns the rows of what the environment alone changes."""
    out = render(ns, "no-switch", [], base)
    rows = []
    try:
        for slug, b in base.items():
            wav = out / "native" / b["name"]
            row = compare_render("wave-tables", slug, wav, b)
            if row:
                rows.append(row)
            if wav.exists():
                b["gaps"] = gaps(wav, b["oracle"], b["median"])
                b["hash"] = hashlib.sha256(wav.read_bytes()).digest()
    finally:
        shutil.rmtree(out, ignore_errors=True)
    return rows


def run_switch(ns: argparse.Namespace, name: str, base: dict[str, dict]) -> list[dict]:
    """Rows of the programs whose gaps switch `name` moves or whose render fails."""
    base = programs_of(name, base)
    out = render(ns, name, SWITCHES[name], base)
    try:
        found = (compare_render(name, s, out / "native" / b["name"], b) for s, b in base.items())
        return [r for r in found if r]
    finally:
        shutil.rmtree(out, ignore_errors=True)


def excess(row: dict, side: str) -> float:
    """Summed excess over the census limits, the distance one program is from matching."""
    return sum(max(abs(float(row[f"{side}_{m}"])) / cm.LIMITS[m] - 1.0, 0.0) for m in METRICS)


def summarise(rows: list[dict]) -> list[tuple]:
    """Per switch: programs moved, better, worse, and the summed excess it removes."""
    out: dict[str, list] = {}
    for r in rows:
        if r.get("status", "ok") != "ok":
            continue
        s = out.setdefault(r["switch"], [0, 0, 0, 0.0])
        d = excess(r, "base") - excess(r, "new")
        s[0] += 1
        s[1] += d > 0.1
        s[2] += d < -0.1
        s[3] += d
    return sorted(((k, *v) for k, v in out.items()), key=lambda t: -t[4])


def write_rows(path: Path, rows: list[dict]) -> None:
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, FIELDS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--only", action="append", choices=sorted(SWITCHES))
    ap.add_argument(
        "--wave-tables",
        type=Path,
        help="the OS update file (`NS4_WAVE_TABLES`): switches that read it then act; its own "
        "effect is reported as the switch `wave-tables`",
    )
    ns = ap.parse_args(argv)
    ns.work = ns.work.resolve()
    base = baselines(ns.work, [r for r in fc.load_index(ns.work) if "error" not in r])
    check_baseline(ns, base)
    rows: list[dict] = []
    if ns.wave_tables:
        os.environ["NS4_WAVE_TABLES"] = str(ns.wave_tables.resolve())
        rows = rebase(ns, base)
    failures = []
    write_rows(ns.out, rows)
    for name in ns.only or SWITCHES:
        try:
            got = run_switch(ns, name, base)
        except subprocess.CalledProcessError as e:
            print(f"{name}: failed: {e.stderr[-300:]!r}", file=sys.stderr, flush=True)
            failures.append(name)
            continue
        rows += got
        failed = sum(r["status"] != "ok" for r in got)
        note = f" ({failed} missing or silent)" if failed else ""
        print(name, f"{summarise(got) or 'no program moved'}{note}", flush=True)
        write_rows(ns.out, rows)
    for line in summarise(rows):
        print("%-28s moved %3d better %3d worse %3d removed %7.1f" % line)
    if failures:
        print(f"failed switches, not in {ns.out}: {', '.join(failures)}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
