#!/usr/bin/env python3
"""Soft against hard timbre of every factory program whose sample has a velocity low-pass.

Each program plays key 60 at velocity 40 and 127 three times: in the core without the low-pass
(`--sample-vel-filter off`), in the core with it, and in `lle_engine_run --sample-sty`. The number
compared is how much the level of an upper band relative to the whole note moves between the two
velocities, so level, other port gaps that do not depend on velocity and the FX mostly cancel.

    cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run \
        --bin sample_style_probe
    target/release/sample_style_probe BACKUP.ns4b > layers.jsonl
    NS4_WAVE_TABLES=UPDATE.exe uv run python tools/sample_vel_programs.py BACKUP.ns4b \
        layers.jsonl LLE_DIR --out rows.csv

Note: `docs/research/sample-vel-filter.md`. Reads local firmware and vendor samples; writes
numbers only (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import statistics
import struct
import subprocess
import sys
import tempfile
import zipfile
from collections import defaultdict
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import sample_pitch_census as spc  # noqa: E402
import sample_vel_lle as svl  # noqa: E402

KEY, VELOCITIES = 60, (40, 127)
#: Upper bands compared, Hz.
BANDS = {"2.25-4.5k": (2250, 4500), "4.5-18k": (4500, 18000)}
#: The note: held this long, s.
HOLD_S = 0.5
#: The ARM timer of the LLE runs at 24 kHz; the note starts at this tick.
TICK_HZ, NOTE_TICK = 24_000, 2000
#: `sty` byte 4 values with a low-pass.
FILTERED = tuple(mode for mode, flag in svl.FLAGS.items() if flag & 7)
#: A band below this level relative to the note (both velocities) says nothing.
FLOOR_DB = -75.0


def read_wav(path: Path) -> tuple[int, np.ndarray]:
    """`(rate, mono)` of a 32 bit float WAV."""
    data = path.read_bytes()
    at, rate, channels, pcm = 12, 0, 0, b""
    while at + 8 <= len(data):
        tag, size = data[at : at + 4], struct.unpack_from("<I", data, at + 4)[0]
        body = data[at + 8 : at + 8 + size]
        if tag == b"fmt ":
            channels, rate = struct.unpack_from("<HI", body, 2)
        elif tag == b"data":
            pcm = body
        at += 8 + size + (size & 1)
    return rate, np.frombuffer(pcm, "<f4").reshape(-1, channels).mean(axis=1)


def band_levels(rate: int, mono: np.ndarray, start_s: float) -> dict[str, float] | None:
    """Level of each band relative to the whole window, dB; `None` for a silent window."""
    window = mono[int(start_s * rate) : int((start_s + HOLD_S) * rate)].astype(np.float64)
    if window.size == 0 or np.abs(window).max() < 1e-5:
        return None
    power = np.abs(np.fft.rfft(window * np.hanning(window.size))) ** 2
    hz = np.fft.rfftfreq(window.size, 1 / rate)
    total = power[hz >= 20].sum()
    out = {}
    for name, (low, high) in BANDS.items():
        share = power[(hz >= low) & (hz < high)].sum() / total
        out[name] = float(10 * np.log10(max(share, 1e-12)))
    return out


def moves(soft: dict | None, hard: dict | None) -> dict[str, float | None]:
    """Soft minus hard level per band; `None` when silent or under the floor at both."""
    out: dict[str, float | None] = {}
    for name in BANDS:
        if soft is None or hard is None or max(soft[name], hard[name]) < FLOOR_DB:
            out[name] = None
        else:
            out[name] = soft[name] - hard[name]
    return out


def summarise(rows: list[dict], band: str) -> dict[str, float | int]:
    """Gap to the LLE before and after over the programs that have all three numbers."""
    used = [r for r in rows if all(r[who][band] is not None for who in ("off", "on", "lle"))]
    off = [abs(r["off"][band] - r["lle"][band]) for r in used]
    on = [abs(r["on"][band] - r["lle"][band]) for r in used]
    if not used:
        return {"programs": 0}
    return {
        "programs": len(used),
        "lle move median": statistics.median(r["lle"][band] for r in used),
        "gap off median": statistics.median(off),
        "gap on median": statistics.median(on),
        "gap off mean": statistics.fmean(off),
        "gap on mean": statistics.fmean(on),
        "closer by 1 dB": sum(a - b > 1 for a, b in zip(off, on, strict=True)),
        "farther by 1 dB": sum(b - a > 1 for a, b in zip(off, on, strict=True)),
    }


def selected(layers: list[dict], mode_of) -> dict[str, dict[int, str]]:  # noqa: ANN001
    """`{program label: {layer: sample}}` of the programs with a filtered sample."""
    programs: dict[str, dict[int, str]] = defaultdict(dict)
    for layer in layers:
        programs[layer["program"]][layer["layer"]] = layer["entry"]
    return {p: v for p, v in programs.items() if any(mode_of(e) in FILTERED for e in v.values())}


def labels(z: zipfile.ZipFile) -> dict[str, str]:
    """`{probe label: entry}` from the bank and slot words of each program header."""
    out = {}
    for name in z.namelist():
        if name.endswith(".ns4p"):
            bank, slot = struct.unpack_from("<HH", z.read(name), 0x0C)
            out[f"{chr(65 + bank)}:{slot // 8 + 1}{slot % 8 + 1} Program"] = name
    return out


def render(ns: argparse.Namespace, entry: str, layers: dict[int, str]) -> dict:  # pragma: no cover
    """The three soft against hard moves of one program."""
    levels: dict[str, list] = {"off": [], "on": [], "lle": []}
    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(ns.backup) as z:
        work = Path(tmp)
        (work / "p.ns4p").write_bytes(z.read(entry))
        image = spc.image_dir(ns.lle_dir.resolve(), work / "img", work / "p.ns4p")
        sample_args = []
        for index, sample in sorted(layers.items()):
            path = work / f"s{index}.nsmp4"
            path.write_bytes(z.read(sample))
            if not sample_args:
                sample_args = ["--sample", str(path), "--sample-sty"]
            sample_args += ["--sample-layer", f"{'abc'[index]}={path}"]
        for velocity in VELOCITIES:
            for who in ("off", "on"):
                wav = work / f"{who}{velocity}.wav"
                frames = str(int(HOLD_S * 48_000))
                cmd = [str(ns.ns4), "render-patch", entry, "--backup", str(ns.backup)]
                cmd += ["--note", str(KEY), "--velocity", str(velocity), "--wav", str(wav)]
                cmd += ["--frames", frames, "--hold", frames, "--sample-vel-filter", who]
                subprocess.run(cmd, capture_output=True, timeout=900, check=True)
                levels[who].append(band_levels(*read_wav(wav), 0.0))
            wav = work / f"lle{velocity}.wav"
            ticks = NOTE_TICK + int(HOLD_S * TICK_HZ)
            cmd = [str(ns.binary), "--dir", str(image), "--ticks", str(ticks), "--runs", "1"]
            cmd += ["--keep-boot-ports", "--volume", "127", "--master-clock"]
            cmd += ["--sharc-tier", "uop", "--note-on", f"{NOTE_TICK}:{KEY}:{velocity}"]
            cmd += [*sample_args, "--wav", str(wav)]
            subprocess.run(cmd, capture_output=True, timeout=900, check=True)
            levels["lle"].append(band_levels(*read_wav(wav), NOTE_TICK / TICK_HZ))
    return {who: moves(*pair) for who, pair in levels.items()}


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("backup", type=Path)
    ap.add_argument("layers", type=Path, help="`sample_style_probe` output")
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ap.add_argument("--ns4", type=Path, default=Path("target/release/ns4"))
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--limit", type=int)
    ns = ap.parse_args(argv)
    ns.backup = ns.backup.resolve()
    layers = [json.loads(line) for line in ns.layers.read_text().splitlines() if line]
    with zipfile.ZipFile(ns.backup) as z:
        modes = {e: svl.sty_of(z.read(e))[4] for e in {x["entry"] for x in layers}}
        names = labels(z)
    chosen = sorted(selected(layers, modes.get).items())[: ns.limit]

    def one(item: tuple[str, dict[int, str]]) -> dict:
        label, samples = item
        try:
            row = render(ns, names[label], samples)
        except (subprocess.SubprocessError, OSError, ValueError) as error:
            row = {who: dict.fromkeys(BANDS) for who in ("off", "on", "lle")}
            print(f"{names[label]}: {error}", file=sys.stderr)
        return {"program": names[label], **row}

    with cf.ThreadPoolExecutor(ns.jobs) as pool:
        rows = list(pool.map(one, chosen))
    head = ["program"] + [f"{who} {band}" for band in BANDS for who in ("off", "on", "lle")]
    lines = [",".join(head)]
    for row in rows:
        cells = [row["program"].removeprefix("Program/").removesuffix(".ns4p")]
        cells += [
            "" if row[who][band] is None else f"{row[who][band]:.1f}"
            for band in BANDS
            for who in ("off", "on", "lle")
        ]
        lines.append(",".join(cells))
    ns.out.write_text("\n".join(lines) + "\n")
    print(f"{len(rows)} programs")
    for band in BANDS:
        print(band, json.dumps(summarise(rows, band)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
