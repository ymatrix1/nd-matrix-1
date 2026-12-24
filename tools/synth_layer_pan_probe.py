#!/usr/bin/env python3
"""LLE output of one synth program at several stored layer pan values
(`docs/research/synth-layer-pan.md`).

Writes the 7-bit layer A pan field of a `.ns4p` and renders it in the LLE with effects off, then
prints the left and right level. The program must have one audible synth layer (layer A) and every
effect off: an effect would change the two levels, so a program with one on is refused.

    cargo build --release -p nord-core --bin ns4
    cargo build --release -p nord-tools --bin lle_engine_run
    uv run --with numpy --with scipy python tools/synth_layer_pan_probe.py PROGRAM.ns4p \
        --lle-dir DIR --work W --raw 0,4,32,96,124

`PROGRAM.ns4p` and `W` hold vendor-derived data: keep them out of the repository.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import lle_full_census as census

#: VERIFIED (run): file bit of the layer A pan field of a `.ns4p` (MSB first); B and C follow
#: every 31 bits.
PAN_BIT, PAN_STRIDE, PAN_BITS = 3111, 31, 7


def write_pan(program: bytes, raw: int, layer: int = 0) -> bytes:
    """`program` with the pan field of `layer` (0 to 2) set to the 7-bit `raw`."""
    if not 0 <= raw < 1 << PAN_BITS:
        raise ValueError(f"pan field is 7 bits, got {raw}")
    out = bytearray(program)
    for i in range(PAN_BITS):
        bit = PAN_BIT + PAN_STRIDE * layer + i
        mask = 0x80 >> (bit % 8)
        if raw >> (PAN_BITS - 1 - i) & 1:
            out[bit // 8] |= mask
        else:
            out[bit // 8] &= ~mask & 0xFF
    return bytes(out)


def effects_on(doc: dict) -> list[str]:
    """The effects a converted program (`ns4 convert --to-json`) has switched on for layer A."""
    fx = doc["synth"].get("fx_a", {})
    on = [key for key, value in fx.items() if key.endswith("_enabled") and value]
    if doc.get("global", {}).get("master_compressor"):
        on.append("master_compressor")
    return on


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    import numpy as np
    from scipy.io import wavfile

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--raw", default="0,4,32,64,96,124")
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ap.add_argument("--ns4", type=Path, default=Path("target/release/ns4"))
    ns = ap.parse_args(argv)
    census.NOTE_OFF, census.TICKS = 7_500, 8_000
    ns.work.mkdir(parents=True, exist_ok=True)
    work = ns.work.resolve()
    base = ns.program.read_bytes()
    converted = work / "program.json"
    convert = [str(ns.ns4.resolve()), "convert", str(ns.program), "--to-json", str(converted)]
    subprocess.run(convert, check=True, capture_output=True)
    if on := effects_on(json.loads(converted.read_text(encoding="utf-8"))):
        raise SystemExit(f"{ns.program.name} has effects on ({', '.join(on)}): switch them off")
    for raw in (int(v) for v in ns.raw.split(",")):
        slug = f"pan{raw}"
        program = work / f"{slug}.ns4p"
        program.write_bytes(write_pan(base, raw))
        row = {"slug": slug, "program": str(program), "dry_program": str(program)}
        row |= {"engines": ["synth"], "reverb_type": None}
        status = census.run_oracle(work, ns.lle_dir.resolve(), ns.exe.resolve(), row, "dry")
        if status["rc"] != 0:
            raise RuntimeError(f"{slug}: {status.get('error')}")
        _, x = wavfile.read(census.paths(work, slug, "dry")[0])
        x = x / 32768.0 if x.dtype == np.int16 else x.astype(float)
        left, right = (20 * np.log10(np.sqrt((x[:, i] ** 2).mean()) + 1e-12) for i in (0, 1))
        print(f"raw {raw:3d}: left {left:7.2f} dB  right {right:7.2f} dB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
