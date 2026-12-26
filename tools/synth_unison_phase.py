#!/usr/bin/env python3
"""Unison onset of the native synth against the LLE (`docs/research/synth-unison-phase.md`).

Builds PURE square and PURE saw variants of one factory program, renders each at Unison 0, 1 and 3
in the LLE and natively (with and without `--legacy-synth-unison-sync`), and prints the level
envelope of
Unison 1 and 3 against Unison 0, with its RMS difference to the LLE.

    cargo build --release -p nord-core --bin ns4
    cargo build --release -p nord-tools --bin lle_engine_run
    uv run --with numpy --with scipy python tools/synth_unison_phase.py \
        --backup BK.ns4b --lle-dir DIR --work W

`W` holds vendor-derived programs, EEPROM images and audio: keep it out of the repository.
"""

from __future__ import annotations

import argparse
import copy
import json
import subprocess
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import lle_full_census as census

SOURCE_ENTRY = "Program/Bank A/Smooth Lead.ns4p"
#: `(label, wave index of ANALOG category 0, waveform field)`.
WAVES = (("square", 3, "Pulse"), ("saw", 2, "Saw"))
UNISON = (0, 1, 3)
NOTE, NOTE_OFF, TICKS, VELOCITY = 71, 23_500, 24_000, 100
NATIVE_FRAMES = 144_000
#: Envelope: `POINTS` windows of `WINDOW_S`, one every `WINDOW_S`, from the onset.
WINDOW_S, POINTS = 0.05, 18
#: The onset is the first sample above this fraction of the peak.
ONSET = 1e-4


def edit_program(doc: dict, wave: int, waveform: str, unison: int) -> dict:
    """`doc` with layer A a plain PURE oscillator: no filter, LFO, envelopes, vibrato or reverb."""
    out = copy.deepcopy(doc)
    layer = out["synth"]["layer_a"]
    layer.update(
        osc_category=0,
        osc_wave=wave,
        waveform=waveform,
        unison=unison,
        filter_on=False,
        vibrato_mode=0,
        lfo_amount=0.0,
        osc_env_amount=0.0,
        filter_env_amount=0.0,
        glide=0.0,
        detune=0.0,
        env_attack_ms=0.0,
    )
    layer["raw"]["osc_env_idx"] = [0, 0, 0]
    layer["filter_cutoff_morph"] = {"wheel": 0.0, "aftertouch": 0.0, "ctrl_pedal": 0.0}
    out["synth"]["fx_a"]["reverb_enabled"] = False
    return out


def envelope(x, sr: int):
    """Level in dB of `POINTS` windows of the first channel, from the onset."""
    import numpy as np

    x = np.asarray(x, dtype=float)
    if x.ndim > 1:
        x = x[:, 0]
    x = x[int(np.argmax(np.abs(x) > ONSET * np.abs(x).max())) :]
    step = int(WINDOW_S * sr)
    if len(x) < POINTS * step:
        raise ValueError(f"render too short: {len(x)} frames")
    return np.array(
        [10 * np.log10((x[k * step : (k + 1) * step] ** 2).mean() + 1e-20) for k in range(POINTS)]
    )


def run(cmd: list[str]) -> None:  # pragma: no cover - needs the binaries
    subprocess.run(cmd, check=True, capture_output=True)


def read(path: Path):  # pragma: no cover - needs scipy and renders
    import numpy as np
    from scipy.io import wavfile

    sr, x = wavfile.read(path)
    return (x / 32768.0 if x.dtype == np.int16 else x.astype(float)), sr


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    import numpy as np

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ns = ap.parse_args(argv)
    ns4 = str((ns.bin / "ns4").resolve())
    ns.work.mkdir(parents=True, exist_ok=True)
    work = ns.work.resolve()
    run([ns4, "backup", str(ns.backup), "--extract", SOURCE_ENTRY, str(work / "source.ns4p")])
    run([ns4, "convert", str(work / "source.ns4p"), "--to-json", str(work / "source.json")])
    source = json.loads((work / "source.json").read_text(encoding="utf-8"))
    census.NOTE, census.NOTE_OFF, census.TICKS = NOTE, NOTE_OFF, TICKS
    natives = {"native": ["--synth-unison-weights", "--legacy-synth-unison-sync"]}
    natives["sync"] = ["--synth-unison-weights"]
    levels: dict[tuple[str, int, str], object] = {}
    for label, wave, waveform in WAVES:
        for unison in UNISON:
            slug = f"{label}{unison}"
            doc = edit_program(source, wave, waveform, unison)
            (work / f"{slug}.json").write_text(json.dumps(doc), encoding="utf-8")
            program = work / f"{slug}.ns4p"
            run([ns4, "convert", str(work / f"{slug}.json"), "--to-ns4p", str(program)])
            row = {"slug": slug, "program": str(program), "dry_program": str(program)}
            row |= {"engines": ["synth"], "reverb_type": None}
            status = census.run_oracle(
                work, ns.lle_dir.resolve(), (ns.bin / "lle_engine_run").resolve(), row, "dry"
            )
            if status["rc"] != 0:
                raise RuntimeError(f"{slug}: {status.get('error')}")
            wav = census.paths(work, slug, "dry")[0]
            levels[label, unison, "lle"] = envelope(*read(wav))
            for name, flags in natives.items():
                out = work / f"{slug}.{name}.wav"
                render = [ns4, "render-patch", str(program), "--note", str(NOTE)]
                render += ["--velocity", str(VELOCITY), "--frames", str(NATIVE_FRAMES)]
                run([*render, "--hold", str(NATIVE_FRAMES), "--wav", str(out), *flags])
                levels[label, unison, name] = envelope(*read(out))
    for label, _, _ in WAVES:
        for unison in UNISON[1:]:
            rel = {
                n: levels[label, unison, n] - levels[label, 0, n].mean()
                for n in ("lle", "native", "sync")
            }
            for name, env in rel.items():
                rms = float(np.sqrt(np.mean((env - rel["lle"]) ** 2)))
                print(f"{label} {unison} {name:6s} first100ms {env[:2].mean():+.1f} rms {rms:.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
