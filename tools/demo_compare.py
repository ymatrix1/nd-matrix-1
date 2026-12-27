#!/usr/bin/env python3
"""Recording against native core against LLE, on the transcribed notes of a sound bank demo.

For each demo of a config file: cut a passage of the recording and its note list, play the notes
with `ns4 render-patch` (default and opt-in variants) and with the LLE (`lle_engine_run`, through
`lle_full_census`), line the attacks up, keep the windows where the pitches agree
(`demo_metrics.trust_mask`) and write one row of gap figures per pair. Absolute level and key
velocity are not compared: every note is played at the config's fixed velocity.

    export NS4_WAVE_TABLES=<OS update file>
    uv run python tools/demo_compare.py --config demos.json --work W --backup sel.ns4b \
        --index W/census/index.jsonl --lle-dir DIR --out docs/research/data/X.csv

Config: a list of `{"program", "passage": [t0, t1], "wav", "notes", "offset", "velocity",
"legato", "lle": true|false, "variants": {name: [flags]}}`; `offset` is sounding pitch minus key,
or `"auto"`. `--tails` writes the last release of each whole demo instead, and `--velocities
60,90,120` the default core at those velocities over one mask. `--note 48` only renders one held key
(core, variants and LLE under `W/note/`), for `demo_notes.py trace`.

Everything under `W` is derived from vendor audio and programs: keep it out of the repository.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import demo_metrics as dm
import demo_notes as dn
import numpy as np
from compare_core_lle import resample_fft
from wav_stats import read_wav

RATE = 48000
LLE_RATE = 43402.34375
TICK_RATE = 24000
#: Ticks before the first note, as the census uses: the boot's program recall is done by then.
LEAD_TICKS = 1500
TAIL_S = 1.0
#: EMPIRICAL: events 24 ticks (1 ms) apart do not fault the LLE piano route; two on one tick did.
SPREAD_TICKS = 24
LLE_TIMEOUT_S = 5400


def load_wav(path: Path) -> np.ndarray:
    """A WAV as `(frames, 2)` at 48 kHz."""
    x, rate = read_wav(path.read_bytes())
    if x.shape[1] == 1:
        x = np.repeat(x, 2, axis=1)
    if rate == RATE:
        return x[:, :2]
    exact = LLE_RATE if abs(rate - LLE_RATE) < 2 else rate
    n = round(len(x) * RATE / exact)  # resample_fft pads to a whole ratio: trim the pad
    return np.stack([resample_fft(x[:, c], exact, RATE)[:n] for c in (0, 1)], axis=1)


def passage(demo: dict) -> dict:
    """The note events of the passage, keys instead of sounding pitches, one velocity."""
    doc = dn.window(json.loads(Path(demo["notes"]).read_text()), *demo["passage"])
    notes = dn.transpose(doc["events"], -demo.get("offset", 0))
    notes = [{**n, "velocity": demo.get("velocity", 90)} for n in notes]
    if demo.get("legato"):
        notes = dn.legato(notes)
    return {"events": notes, "pedal": doc["pedal"]}


def hw_passage(demo: dict) -> np.ndarray:
    t0, t1 = demo["passage"]
    x = load_wav(Path(demo["wav"]))[int(t0 * RATE) : int((t1 + TAIL_S) * RATE)]
    return dm.delay(x, 0, int((t1 - t0 + TAIL_S) * RATE))


def frames_of(demo: dict) -> int:
    return int((demo["passage"][1] - demo["passage"][0] + TAIL_S) * RATE)


def render_command(
    ns4: Path, backup: Path, entry: str, events: Path, frames: int, flags: list[str], wav: Path
) -> list[str]:
    cmd = [str(ns4), "render-patch", entry, "--backup", str(backup), "--events", str(events)]
    return cmd + ["--frames", str(frames), *flags, "--wav", str(wav)]


def lle_ticks(demo: dict) -> int:
    return LEAD_TICKS + int((demo["passage"][1] - demo["passage"][0] + TAIL_S) * TICK_RATE)


def lle_extra(demo: dict, row: dict) -> tuple[str, ...]:
    """Options after the census ones: the passage length and a second piano layer."""
    extra = ["--ticks", str(lle_ticks(demo))]
    if demo.get("second_piano"):
        extra += ["--library-second", demo["second_piano"]]
    return tuple(extra)


def lle_script(demo: dict) -> list[str]:
    """The passage for the LLE: no CC64, no two events on one tick.

    Its piano route stopped on an ARM fault after a pedal release and after two events on a tick.
    """
    script = dn.tick_script(dn.fold_pedal(passage(demo)), LEAD_TICKS, TICK_RATE)
    return dn.spread(script, SPREAD_TICKS)


def render_lle(demo: dict, row: dict, work: Path, lle_dir: Path, exe: Path) -> Path | None:
    """One oracle render of the passage (skipped when already there); None when it failed."""
    import lle_full_census as fc

    fc.TIMEOUT_S = LLE_TIMEOUT_S
    script = lle_script(demo)
    wav, _ = fc.paths(work, row["slug"], "wet")
    if not fc.done(work, row["slug"], "wet"):
        result = fc.run_oracle(
            work, lle_dir, exe, row, "wet", script=script, extra=lle_extra(demo, row)
        )
        print(row["slug"], "lle", result, flush=True)
    return wav if fc.done(work, row["slug"], "wet") else None


def render_native_np(demo: dict, row: dict, work: Path, exe: Path, backup: Path) -> Path | None:
    """The census native render with the piano muted (mixed programs), on the oracle's ticks."""
    out = work / "np" / row["slug"]
    out.mkdir(parents=True, exist_ok=True)
    (out / "only.txt").write_text(row["entry"] + "\n")
    cmd = [str(exe), str(backup), str(out), "--only-file", str(out / "only.txt")]
    cmd += ["--ticks", str(lle_ticks(demo)), "--no-dry"]
    for event in lle_script(demo):
        cmd += ["--event", event]
    subprocess.run(cmd, check=True, capture_output=True)
    wav = out / "native" / f"{row['slug']}.wet-np.wav"
    return wav if wav.exists() else None


def align(hw: np.ndarray, x: np.ndarray, lead_s: float = 0.0) -> np.ndarray:
    """`x` without its lead-in, delayed so its attacks fall on the recording's."""
    x = x[int(lead_s * RATE) :]
    x = dm.delay(x, 0, len(hw))
    return dm.delay(x, dm.onset_lag(hw, x, RATE), len(hw))


OFFSETS = (-24, -12, 0, 12, 24)


def pitch_sim(ref: np.ndarray, x: np.ndarray) -> float:
    """Mean semitone-spectrum cosine of `x` with `ref` over the frames where `ref` sounds."""
    a = dm.semitone_frames(ref, RATE)
    loud = a.sum(axis=1) > 0.05 * a.sum(axis=1).max()
    s = dm.similarity(a, dm.semitone_frames(x, RATE))
    s = s[loud[: len(s)]]
    return float(s.mean()) if s.size else float("nan")  # a silent reference has no pitches


def best_offset(demo: dict, render, hw: np.ndarray) -> tuple[int, float]:
    """The octave offset whose default render plays the recording's pitches best.

    `render(demo)` returns the render of a demo dict; the score is `pitch_sim`.
    """
    scores = [(pitch_sim(hw, align(hw, render({**demo, "offset": o}))), o) for o in OFFSETS]
    score, offset = max(scores)
    return offset, score


def mixed(row: dict) -> bool:
    """Whether the LLE run of this program leaves its piano out: a mixed program read with the
    piano bus tap configuration. By default the oracle plays the piano too (D1768)."""
    import lle_full_census as fc

    return fc.native_variant(row, "wet") == "wet-np"


def compare_demo(
    demo: dict, renders: dict[str, np.ndarray], lle: np.ndarray | None, core_np: np.ndarray | None
) -> list[dict]:
    """The rows of one demo: each render against the recording, and core against the LLE.

    With `core_np` (the core without its piano, for a mixed program) the LLE is only compared
    with that render: a render that lacks the piano says nothing about the recording.
    """
    hw = hw_passage(demo)
    notes = passage(demo)["events"]
    aligned = {name: align(hw, x) for name, x in renders.items()}
    if lle is not None and core_np is None:
        aligned["lle"] = align(hw, lle, LEAD_TICKS / TICK_RATE)
    # one mask for every row: a window is believed when any renderer plays its pitches
    mask, share = dm.trust_mask(hw, list(aligned.values()), RATE)
    base = {"program": demo["program"], "trusted": round(share, 2), "notes": len(notes)}
    rows = []
    for name, x in aligned.items():
        row = base | {"sim": name, "ref": "recording", "pitch_sim": pitch_sim(hw, x)}
        rows.append(row | dm.measure(hw, x, RATE, notes, mask))
    if lle is not None:
        ref = align(hw, lle, LEAD_TICKS / TICK_RATE)
        sim = aligned["default"]
        if core_np is not None:  # rendered on the oracle's ticks: same lead-in
            sim = align(ref, core_np, LEAD_TICKS / TICK_RATE)
        inner, share = dm.trust_mask(ref, [sim], RATE)
        row = base | {"sim": "default" if core_np is None else "default-np", "ref": "lle"}
        row |= {"trusted": round(share, 2), "pitch_sim": pitch_sim(ref, sim)}
        rows.append(row | dm.measure(ref, sim, RATE, notes, inner))
    return rows


def core_renderer(ns: argparse.Namespace, row: dict):
    """`render(demo, name, flags)`: the passage of a demo dict through `ns4 render-patch`."""
    out = ns.work / "core" / row["slug"]
    out.mkdir(parents=True, exist_ok=True)

    def render(d: dict, name: str = "default", flags: list[str] | None = None) -> np.ndarray:
        events = out / f"{name}.events.json"
        events.write_text(json.dumps(passage(d)))
        wav = out / f"{name}.wav"
        cmd = render_command(
            ns.bin / "ns4", ns.backup, row["entry"], events, frames_of(d), flags or [], wav
        )
        subprocess.run(cmd, check=True, capture_output=True)
        return load_wav(wav)

    return render


def resolve_offset(demo: dict, render) -> dict:
    """The demo with a number in `offset`: `"auto"` is searched on its passage."""
    if demo.get("offset") != "auto":
        return demo
    offset, score = best_offset(demo, render, hw_passage(demo))
    print(demo["program"], "offset", offset, "similarity", round(score, 2), flush=True)
    return {**demo, "offset": offset}


def velocity_rows(demo: dict, ns: argparse.Namespace, row: dict, values: list[int]) -> list[dict]:
    """The default core at each velocity against the recording, all over the config's mask."""
    render = core_renderer(ns, row)
    demo = resolve_offset(demo, render)
    hw = hw_passage(demo)
    base = align(hw, render(demo, "velocity"))
    mask, share = dm.trust_mask(hw, [base], RATE)
    notes = passage(demo)["events"]
    rows = []
    for velocity in values:
        x = align(hw, render({**demo, "velocity": velocity}, "velocity"))
        head = {"program": demo["program"], "velocity": velocity, "trusted": round(share, 2)}
        rows.append(head | dm.measure(hw, x, RATE, notes, mask))
    return rows


def tail_row(demo: dict, ns: argparse.Namespace, row: dict) -> dict:
    """The whole demo through the default core, and the decay of its last release on both."""
    demo = resolve_offset(demo, core_renderer(ns, row))
    hw = load_wav(Path(demo["wav"]))
    full = {**demo, "passage": [0.0, len(hw) / RATE]}
    out = ns.work / "core" / row["slug"]
    out.mkdir(parents=True, exist_ok=True)
    events, wav = out / "tail.events.json", out / "tail.wav"
    events.write_text(json.dumps(passage(full)))
    cmd = render_command(
        ns.bin / "ns4", ns.backup, row["entry"], events, len(hw) + 2 * RATE, [], wav
    )
    subprocess.run(cmd, check=True, capture_output=True)
    x = align(dm.delay(hw, 0, len(hw) + 2 * RATE), load_wav(wav))
    return {
        "program": demo["program"],
        "sim": "default",
        "ref": "recording",
        "end_decay_ref": dm.end_decay(hw, RATE),
        "end_decay_sim": dm.end_decay(x, RATE),
    }


def write_csv(rows: list[dict], path: Path) -> None:
    fields: list[str] = []
    for r in rows:
        fields += [k for k in r if k not in fields]
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, fields, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({k: (round(v, 2) if isinstance(v, float) else v) for k, v in r.items()})


def render_note(demo: dict, ns: argparse.Namespace, row: dict, midi: int) -> Path:
    """One key held 2.9 s through the core, its variants and the LLE, under `work/note/<slug>`."""
    out = ns.work / "note" / row["slug"]
    (out / "lle").mkdir(parents=True, exist_ok=True)
    notes = out / "notes.json"
    event = {"midi": midi, "onset_s": 0.0, "offset_s": 2.9, "velocity": 90}
    notes.write_text(json.dumps({"events": [event]}))
    held = {**demo, "passage": [0.0, 3.0], "notes": str(notes), "offset": 0, "legato": False}
    render = core_renderer(argparse.Namespace(**{**vars(ns), "work": out}), row)
    for name, flags in ({"default": []} | demo.get("variants", {})).items():
        render(held, name, flags)
    if ns.lle_dir:
        exe = (ns.bin / "lle_engine_run").resolve()
        render_lle(held, row, out / "lle", ns.lle_dir, exe)
    return out


def run_demo(demo: dict, ns: argparse.Namespace, index: dict[str, dict]) -> list[dict]:
    row = index[demo["program"]]
    slug = row["slug"]
    render = core_renderer(ns, row)
    demo = resolve_offset(demo, render)
    renders = {
        name: render(demo, name, flags)
        for name, flags in ({"default": []} | demo.get("variants", {})).items()
    }
    lle = core_np = None
    if demo.get("lle") and ns.lle_dir:
        world = ns.work / "lle_work" / slug
        world.mkdir(parents=True, exist_ok=True)
        wav = render_lle(demo, row, world, ns.lle_dir, (ns.bin / "lle_engine_run").resolve())
        if wav:
            lle = load_wav(wav)
            if mixed(row):
                native = (ns.bin / "lle_census_native").resolve()
                np_wav = render_native_np(demo, row, ns.work, native, ns.backup)
                core_np = load_wav(np_wav) if np_wav else None
                lle = lle if np_wav else None  # nothing comparable without the muted render
    return compare_demo(demo, renders, lle, core_np)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--config", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--index", type=Path, required=True, help="lle_census_native index.jsonl")
    ap.add_argument("--lle-dir", type=Path)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--only", help="comma separated program names")
    ap.add_argument("--tails", action="store_true", help="only the final release of each demo")
    ap.add_argument("--velocities", help="comma separated: only the default core at each")
    ap.add_argument("--note", type=int, help="only render this key, held, for a pitch trace")
    ns = ap.parse_args(argv)
    if not os.environ.get("NS4_WAVE_TABLES"):
        print("warning: NS4_WAVE_TABLES unset, the core plays placeholder waves", file=sys.stderr)
    ns.work = ns.work.resolve()
    demos = json.loads(ns.config.read_text())
    if ns.only:
        demos = [d for d in demos if d["program"] in ns.only.split(",")]
    rows = [json.loads(line) for line in ns.index.read_text().splitlines() if line.strip()]
    index = {Path(r["entry"]).stem: r for r in rows}
    if ns.note is not None:
        for d in demos:
            print(render_note(d, ns, index[d["program"]], ns.note))
        return 0
    if ns.tails or ns.velocities:
        if ns.tails:
            rows = [tail_row(d, ns, index[d["program"]]) for d in demos]
        else:
            values = [int(v) for v in ns.velocities.split(",")]
            rows = [r for d in demos for r in velocity_rows(d, ns, index[d["program"]], values)]
        write_csv(rows, ns.out)
        print(f"{ns.out}: {len(rows)} rows")
        return 0
    with ThreadPoolExecutor(ns.jobs) as pool:
        results = list(pool.map(lambda d: run_demo(d, ns, index), demos))
    write_csv([r for part in results for r in part], ns.out)
    shutil.rmtree(ns.work / "np", ignore_errors=True)
    print(f"{ns.out}: {sum(map(len, results))} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
