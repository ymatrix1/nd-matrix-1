#!/usr/bin/env python3
"""Which gain of a `.nsmp4` sets the level of a sample note: the map's or the stroke's?

Lowers one gain of a local copy of the sample by 12 dB at a time (the map header, the map record
of the sounding key, every stroke's `+0x39`), renders the program in the LLE and reports how far
the output level moves. See `docs/research/sample-map-gain.md`.

    cargo build --release -p nord-tools --bin lle_engine_run
    uv run --with numpy --with scipy python tools/sample_map_gain_check.py PROGRAM.ns4p \\
        SAMPLE.nsmp4 --lle-dir DIR --work W --key 60

`PROGRAM.ns4p` plays SAMPLE.nsmp4 on one synth layer, the others at level 0. `--key` is the key
that sounds at note 60 (72 for a layer one octave up). The inputs are vendor data: keep them and
`W` out of the repository (D20).
"""

from __future__ import annotations

import argparse
import struct
import sys
import zlib
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import lle_full_census as census

#: VERIFIED: offsets of `cbin/sample.rs`: a chunk is tag, version, length, payload; the `\0map`
#: payload has the header gain at 0 and ten byte key records from 6 (24 bit BE, unity 0x100000);
#: a `\0stk` payload has its gain in dB at 0x39 (f32 BE).
PAYLOAD, KEY_AT, KEY_STRIDE, STROKE_GAIN = 12, 6, 10, 0x39
CHECKSUM_AT, CHECKSUM_FROM = 24, 0x2C
STEP_DB = -12.0


def with_checksum(data: bytearray) -> bytes:
    data[CHECKSUM_AT : CHECKSUM_AT + 4] = struct.pack("<I", zlib.crc32(bytes(data[CHECKSUM_FROM:])))
    return bytes(data)


def lower_q20(data: bytes, at: int, db: float) -> bytes:
    out = bytearray(data)
    value = int.from_bytes(out[at : at + 3], "big")
    out[at : at + 3] = round(value * 10 ** (db / 20)).to_bytes(3, "big")
    return with_checksum(out)


def chunk_offsets(data: bytes, tag: bytes) -> list[int]:
    """File offsets of the payloads of every `tag` chunk, walking the chunk list."""
    at, found = 0x3C, []
    while at + PAYLOAD <= len(data):
        if data[at : at + 4] == tag:
            found.append(at + PAYLOAD)
        at += PAYLOAD + int.from_bytes(data[at + 8 : at + 12], "big")
    return found


def variants(data: bytes, key: int) -> dict[str, bytes]:
    """The sample unchanged and with one gain lowered by 12 dB."""
    (table,) = chunk_offsets(data, b"\0map")
    strokes = bytearray(data)
    for start in chunk_offsets(data, b"\0stk"):
        at = start + STROKE_GAIN
        (gain,) = struct.unpack(">f", strokes[at : at + 4])
        strokes[at : at + 4] = struct.pack(">f", gain + STEP_DB)
    return {
        "unchanged": data,
        "header": lower_q20(data, table, STEP_DB),
        "key": lower_q20(data, table + KEY_AT + KEY_STRIDE * key, STEP_DB),
        "stroke": with_checksum(strokes),
    }


def verdict(levels: dict[str, float]) -> bool:
    """The map gains move the level by the step and the stroke gain does not move it."""
    moved = {name: db - levels["unchanged"] for name, db in levels.items()}
    return (
        abs(moved["header"] - STEP_DB) < 0.5
        and abs(moved["key"] - STEP_DB) < 0.5
        and abs(moved["stroke"]) < 0.1
    )


def level_db(wav: Path) -> float:  # pragma: no cover - needs numpy and a render
    import numpy as np
    from scipy.io import wavfile

    x = wavfile.read(wav)[1].astype(float)
    if np.abs(x).max() > 4:
        x /= 32768
    return float(10 * np.log10((x**2).mean() + 1e-20))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path)
    ap.add_argument("sample", type=Path)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--layer", choices=["a", "b", "c"], default="a")
    ap.add_argument("--key", type=int, default=census.NOTE)
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    work = ns.work.resolve()
    levels = {}
    for name, data in variants(ns.sample.read_bytes(), ns.key).items():
        folder = work / "samples" / name
        folder.mkdir(parents=True, exist_ok=True)
        sample = folder / ns.sample.name
        sample.write_bytes(data)
        program = str(ns.program.resolve())
        row = {"slug": name, "program": program, "dry_program": program}
        row |= {"engines": ["synth", "sample"], "reverb_type": None}
        row |= {"sample": str(sample), "layer_samples": {}}
        if ns.layer != "a":
            row["layer_samples"] = {ns.layer: str(sample)}
        status = census.run_oracle(work, ns.lle_dir.resolve(), ns.exe.resolve(), row, "dry")
        if status["rc"] != 0:
            raise RuntimeError(f"{name}: {status.get('error')}")
        levels[name] = level_db(census.paths(work, name, "dry")[0])
        print(f"{name:10s} {levels[name]:8.2f} dB")
    ok = verdict(levels)
    print("the map gains set the level, the stroke gain does not" if ok else "NOT as recorded")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
