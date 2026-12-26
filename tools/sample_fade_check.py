#!/usr/bin/env python3
"""The word `DM(0x92439)` of a sample voice under each `kSmpDynamic`.

A single layer program is held in the LLE with `kSmpDynamic` set to 0 to 3. When the sample moves
its start under Fast Atk (values 2 and 3, `\\0sty` not beginning `00 01`) the word has to start at
1.0 and go down by `0x3D3CBACC` an SY interrupt to that floor; otherwise it stays on the floor.
See `docs/research/synth-sample-fast-fade.md`.

    python tools/sample_fade_check.py NATIVE/cases.jsonl LLE_DIR --slug SLUG

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import re
import struct
import subprocess
import tempfile
from collections.abc import Sequence
from pathlib import Path

import lle_tiers
import sample_loop_check as slc
import sample_pitch_census as spc

WORD = 0x92439
# the store of the playing routine, two words (both channels) a pass
ROUTINE_PC = 0x1C1147
STEP = struct.unpack(">f", bytes.fromhex("3d3cbacc"))[0]
# run lengths around a note on at tick 2,000: mid fade and after it
TICKS = (2_022, 2_038, 2_060)
TOLERANCE = 1e-5


def expected(passes: int, fades: bool) -> float:
    """The word after `passes` runs of the voice routine."""
    return max(1.0 - passes * STEP, STEP) if fades else STEP


def reading(stdout: str) -> tuple[float, int]:
    """`(word, passes)` of one run's probe and store watch."""
    last = re.search(r"probe sy:.*last \[([0-9a-f]+)\]", stdout)
    writes = re.search(rf"core pc {ROUTINE_PC:#x}: (\d+) writes", stdout)
    if last is None:
        raise RuntimeError("no probe line in the output")
    word = struct.unpack(">f", bytes.fromhex(last.group(1).zfill(8)))[0]
    return word, int(writes.group(1)) // 2 if writes else 0


def verdict(readings: Sequence[tuple[float, int]], fades: bool) -> str:
    if not any(passes for _, passes in readings):
        return "skipped: the voice never played"
    for word, passes in readings:
        if passes and abs(word - expected(passes, fades)) > TOLERANCE:
            return f"NOT as predicted after {passes} passes: {word:.6f}"
    return "ok"


def run(binary: Path, lle_dir: Path, case: dict, program: bytes, ticks: int) -> tuple[float, int]:
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "program.ns4p"
        path.write_bytes(program)
        image = spc.image_dir(lle_dir, Path(tmp) / "img", path)
        cmd = [str(binary), "--dir", str(image), "--ticks", str(ticks), "--runs", "1"]
        cmd += ["--keep-boot-ports", "--volume", "127", "--sample", case["sample"]]
        cmd += ["--note-on", "2000:60:100", "--probe", f"sy:{WORD:#x}:1"]
        cmd += ["--trace-sy-store", f"{WORD:#x}:2"]
        cmd += lle_tiers.flags()
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=1500, check=True)
    return reading(r.stdout)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ap.add_argument("--slug", required=True, help="single layer case to hold")
    ns = ap.parse_args(argv)
    spc_fields = slc.sfc.FIELDS
    spc_fields["dynamics"] = slc.DYNAMICS
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    case = next(c for c in cases if c["slug"] == ns.slug and slc.single_layer(c))
    base = Path(case["program"]).read_bytes()
    moves = not slc.fast_attack_off(Path(case["sample"]).read_bytes())
    print(f"{ns.slug}: the sample {'moves' if moves else 'keeps'} its start under Fast Atk")
    failed = 0
    for dynamics in range(4):
        program = slc.sfc.patch(base, dynamics=dynamics)
        with cf.ThreadPoolExecutor(len(TICKS)) as pool:
            readings = list(
                pool.map(lambda t, p=program: run(ns.binary, ns.lle_dir, case, p, t), TICKS)
            )
        result = verdict(readings, moves and dynamics >= 2)
        words = ", ".join(f"{word:.6f} after {passes}" for word, passes in readings)
        print(f"kSmpDynamic {dynamics}: {words}: {result}")
        failed += result != "ok"
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
