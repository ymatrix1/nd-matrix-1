#!/usr/bin/env python3
"""Checks the synth voice output stage of PNO core 2 against its formula in a full-machine run.

The stage multiplies each voice record by the amp gain word, reads the Filter Drive table and
scales the result into a slot (`docs/research/synth-voice-output-stage.md`). This tool runs
`lle_engine_run` with probes, recomputes voice 0 from the words the run holds and prints the
largest difference from the words the chip wrote. Table entries are probed from the same run and
never written to disk (D128).

    python tools/synth_voice_stage.py --runner target/release/lle_engine_run \
        --lle-dir DIR --program "Bank A/12dB Sweep.ns4p" --work W --ticks 2000 9700
"""

from __future__ import annotations

import argparse
import math
import re
import shutil
import struct
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import make_program_eeprom as mpe

# VERIFIED: PNO core 2 data memory words the stage reads and writes (OS v1.66), checked by this
# tool (max abs err 7.1e-9 on three factory programs, docs/research/synth-voice-output-stage.md).
RECORD = 0xC1F89  # voice 0 samples, 8 words; the next voice is 0x36 words on
GAIN = 0xC10B6  # amp chain times velocity gain, voice 0
PRE = 0xC2952  # second factor before the table
DRIVE = 0xE002A  # drive gain; the drive level is two words on
TABLE = 0xC147E  # centre address of the drive table in use
SHIFT = 0xC1482  # index field of the table: bit position in the low 6 bits
POST_A = 0xC10BC  # first factor after the table
POST_B = 0xC2954  # Ladder24 makeup gain
SLOT = 0xB135C  # output slot of voice 0
PROBE_WORDS = 8
NOTE = ("--note-on", "1500:60:100", "--note-off", "9500:60")
PROBE_LINE = re.compile(r"probe pno2:(0x[0-9a-f]+)\+\d+:.*last \[([0-9a-f ]+)\]")


def f32(word: int) -> float:
    return struct.unpack(">f", word.to_bytes(4, "big"))[0]


def parse_probes(text: str) -> dict[int, list[int]]:
    """Window address to the last words of every `probe pno2:` line."""
    return {
        int(m.group(1), 16): [int(w, 16) for w in m.group(2).split()]
        for m in PROBE_LINE.finditer(text)
    }


def table_scale(shift: int) -> int:
    """Entries per unit of input: the stage takes the index from bit `shift & 0x3f` of `u` in Q31.

    VERIFIED: 512 for the drive tables, 1 for the three entry identity table (same check).
    """
    return 1 << (31 - (shift & 0x3F))


def table_index(u: float, scale: int) -> tuple[int, float]:
    """Entry below the stage input `u` and the fraction towards the next entry."""
    at = scale * u
    low = math.floor(at)
    return low, at - low


def stage_output(
    record: list[float],
    gain: float,
    pre: float,
    drive: float,
    post: float,
    level: float,
    scale: int,
    entry: Callable[[int], float],
) -> list[float]:
    """The formula: `level * post * T(drive * gain * pre * x)` for every record word."""
    out = []
    for x in record:
        low, frac = table_index(drive * gain * pre * x, scale)
        y0 = entry(low)
        out.append(level * post * (y0 + frac * (entry(low + 1) - y0)))
    return out


def window_starts(indices: list[int]) -> list[int]:
    """Probe windows (offsets from the table centre) covering every index and its successor."""
    starts: list[int] = []
    for i in sorted({j for k in indices for j in (k, k + 1)}):
        if not starts or i >= starts[-1] + PROBE_WORDS:
            starts.append(i)
    return starts


def run_probes(cmd: list[str], windows: list[int]) -> dict[int, list[int]]:
    probes = [a for w in windows for a in ("--probe", f"pno2:{w:#x}:{PROBE_WORDS}")]
    out = subprocess.run(cmd + probes, capture_output=True, text=True, check=True).stdout
    got = parse_probes(out)
    missing = [w for w in windows if len(got.get(w, [])) < PROBE_WORDS]
    if missing:
        raise RuntimeError(f"no probe line for {', '.join(f'{w:#x}' for w in missing)}")
    return got


def check(cmd: list[str], tick: int) -> dict[str, float]:
    """One run to `tick` for the inputs, then as many again as the table windows need."""
    cmd = [*cmd, "--ticks", str(tick)]
    words = run_probes(cmd, [RECORD, GAIN, PRE, DRIVE, TABLE, SHIFT, POST_A, POST_B, SLOT])
    record = [f32(w) for w in words[RECORD]]
    slot = [f32(w) for w in words[SLOT]]
    gain, pre = f32(words[GAIN][0]), f32(words[PRE][0])
    drive, level = f32(words[DRIVE][0]), f32(words[DRIVE][2])
    post = f32(words[POST_A][0]) * f32(words[POST_B][0])
    centre = words[TABLE][0]
    scale = table_scale(words[SHIFT][0])
    starts = window_starts([table_index(drive * gain * pre * x, scale)[0] for x in record])
    table: dict[int, float] = {}
    for k in range(0, len(starts), PROBE_WORDS):
        got = run_probes(cmd, [centre + s for s in starts[k : k + PROBE_WORDS]])
        for addr, values in got.items():
            table.update({addr - centre + i: f32(v) for i, v in enumerate(values)})
    want = stage_output(record, gain, pre, drive, post, level, scale, table.__getitem__)
    return {
        "gain": gain,
        "drive": drive,
        "level": level,
        "post": post,
        "scale": scale,
        "peak": max(map(abs, slot)),
        "max_abs_err": max(abs(a - b) for a, b in zip(want, slot, strict=True)),
    }


def link_or_copy(source: Path, target: Path) -> None:
    """A symlink to `source`, or a copy where symlinks are refused (Windows without privilege)."""
    try:
        target.symlink_to(source.resolve())
    except OSError:
        shutil.copyfile(source, target)


def build_world(world: Path, lle_dir: Path, program: Path) -> None:
    """A private image directory: the chip images, and an EEPROM holding the program."""
    shutil.rmtree(world, ignore_errors=True)
    for chip in ("FX", "ORG", "PNO", "SMP", "SY", "arm"):
        (world / chip).mkdir(parents=True)
        for file in (lle_dir / chip).glob("*.bin"):
            if file.name != "eeprom.bin":
                link_or_copy(file, world / chip / file.name)
    eeprom = (lle_dir / "arm" / "eeprom.bin").read_bytes()
    image = mpe.make_image(eeprom, program.read_bytes(), program.stem)
    (world / "arm" / "eeprom.bin").write_bytes(image)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--runner", type=Path, required=True, help="lle_engine_run binary")
    ap.add_argument("--lle-dir", type=Path, required=True, help="directory with the chip images")
    ap.add_argument("--program", type=Path, required=True, help="a .ns4p program file")
    ap.add_argument("--work", type=Path, required=True, help="scratch directory")
    ap.add_argument("--ticks", type=int, nargs="+", default=[2000, 9700])
    args = ap.parse_args(argv)
    world = args.work / "world"
    build_world(world, args.lle_dir, args.program)
    cmd = [str(args.runner), "--dir", str(world), "--runs", "1", "--keep-boot-ports"]
    cmd += ["--volume", "127", *NOTE, "--fx-reverb", "off"]
    cmd += ["--fx-routing", "firmware", "--master-clock"]
    for tick in args.ticks:
        r = check(cmd, tick)
        print(f"{args.program.stem} tick {tick}: " + " ".join(f"{k}={v:.6g}" for k, v in r.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
