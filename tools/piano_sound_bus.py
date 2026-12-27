#!/usr/bin/env python3
r"""Level of every factory piano sound: the LLE layer A bus against the native voices.

One base program with only piano layer A enabled has that layer's sound swapped for each `.npno`
of the backup, so only the sound differs between runs. Each copy goes through both sides:

* LLE: the emulated ARM recalls it, one note is held and SMP bus `0x9404E` is tapped;
* native: `piano_layer_dry` renders the same bytes before level and FX.

The native render is aligned to the bus by cross-correlation and, per window, the gain
(`10 log10` of the energy ratio, LLE over native) and the correlation are reported. A correlation
near 1 with a constant gain means the two play the same waveform on different scales. Sounds are
grouped by the class byte of the file. The LLE capture of a sound is reused while its inputs are
unchanged; the native side is rendered again on every run, so engine flags can be compared:

    cargo build --release -p nord-sharc --bin sharc-live
    cargo build --release -p nord-tools --bin piano_layer_dry
    uv run --with unicorn --with capstone python tools/piano_sound_bus.py \
        --base "factory_programs/Program/Bank A/Astoria Grand.ns4p" --ns4b B.ns4b \
        --fw-dir target/fw_unpacked --eeprom target/oled/eeprom.bin --smp target/oracle/smp.bin \
        --out target/sound-bus --native-flag=--firmware-piano-harpsichord-touch

How many factory programs each class reaches:

    cargo run --release -p nord-tools --bin program_sweep -- B.ns4b --frames 64 > sweep.jsonl
    python tools/piano_sound_bus.py --ns4b B.ns4b --census sweep.jsonl
"""

from __future__ import annotations

import argparse
import hashlib
import json
import statistics
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import arm_piano_bind as pb
import lle_level_patch as patch
import numpy as np
import piano_layer_bus as plb
import smp_bus_levels

#: Byte of the `.npno` file that holds the sound class (`piano/npno_level.rs`).
CLASS_BYTE = 0x44
#: Classes that start a second voice (`piano/velocity_level.rs`), and the harpsichord class.
TWO_VOICE_CLASSES, HARPSICHORD = (1, 2, 3, 5, 6), 7
#: Seconds from the onset: attack, early note, the held window of `smp_bus_levels`.
WINDOWS = (
    (0.0, 0.010),
    (0.010, 0.030),
    (smp_bus_levels.HELD_FROM_S, smp_bus_levels.HELD_TO_S),
)
#: Frames searched for the onset delay of the bus, and frames compared per candidate.
MAX_LAG, LAG_SPAN = 400, 4_000


def mono(data: bytes) -> np.ndarray:
    """Mean of the two channels of `L R` f32 frames."""
    x = np.frombuffer(data[: len(data) // 8 * 8], "<f4").astype(np.float64)
    return x.reshape(-1, 2).mean(axis=1)


def lag_of(late: np.ndarray, early: np.ndarray) -> int:
    """Frames `late` runs behind `early`, by the peak of the normalised cross-correlation."""

    def score(k: int) -> float:
        m = min(LAG_SPAN, len(late) - k, len(early))
        if m <= 0:
            return 0.0
        u, v = late[k : k + m], early[:m]
        d = float(np.linalg.norm(u) * np.linalg.norm(v))
        return float(u @ v) / d if d else 0.0

    return max(range(MAX_LAG), key=score)


def fit(lle: bytes, native: bytes, rate: float = smp_bus_levels.FRAME_RATE) -> dict:
    """`{lag, windows: [(gain_db, correlation) or (None, None)]}` of the two captures."""
    a, b = mono(lle), mono(native)
    lag = lag_of(a, b)
    a = a[lag:]
    windows = []
    for t0, t1 in WINDOWS:
        i, j = int(t0 * rate), int(t1 * rate)
        u, v = a[i:j], b[i:j]
        full = len(u) == len(v) == j - i
        uu, vv = float(u @ u), float(v @ v)
        if not (full and uu and vv):
            windows.append((None, None))
            continue
        windows.append((float(10 * np.log10(uu / vv)), float(u @ v) / float(np.sqrt(uu * vv))))
    return {"lag": lag, "windows": windows}


def work_name(member: str) -> str:
    """The directory name of a sound; a member name that would leave `--out` is refused."""
    name = Path(member).stem.replace(" ", "_")
    if name in ("", ".", ".."):
        raise ValueError(f"unsafe archive member name: {member!r}")
    return name


def sounds(ns4b: Path) -> list[tuple[str, int]]:
    """`(member, class byte)` of every piano of the backup."""
    with zipfile.ZipFile(ns4b) as z:
        names = sorted(n for n in z.namelist() if n.startswith("Piano/") and n.endswith(".npno"))
        out = []
        if len({work_name(n) for n in names}) != len(names):
            raise ValueError("two archive members would share one work directory")
        for name in names:
            with z.open(name) as f:
                out.append((name, f.read(CLASS_BYTE + 1)[CLASS_BYTE]))
    return out


def with_sound(base: bytes, member: str) -> bytes:
    """`base` with layer A playing the sound of `member`; `base` must have only that layer."""
    layers = pb.program_piano_layers(base)
    if not layers["layer_a"]["enabled"] or layers["layer_b"]["enabled"]:
        raise ValueError("the base program needs piano layer A alone")
    return patch.with_piano_field(
        base, "piano_a", "name_hash", pb.nord_name_hash(Path(member).stem)
    )


def census(rows: list[dict]) -> dict:
    """How many programs play, in either scene, a piano layer with a sound of a two-voice class or
    a harpsichord. `rows` are `program_sweep` JSON lines: its `exact_masks` hold the section and
    layer enables of both scenes (bits 2 and 3 are piano A and B)."""
    out = {"programs": 0, "with_piano": 0, "two_voice": 0, "harpsichord": []}
    for row in rows:
        out["programs"] += 1
        masks = row["routing"]["exact_masks"]
        got = [
            row["sounds"][f"piano_{x}_class"]
            for x, bit in (("a", 2), ("b", 3))
            if (masks[0] | masks[1]) >> bit & 1
        ]
        got = [c for c in got if c is not None]
        if not got:
            continue
        out["with_piano"] += 1
        out["two_voice"] += any(c in TWO_VOICE_CLASSES for c in got)
        if HARPSICHORD in got:
            out["harpsichord"].append(row["entry"])
    out["harpsichord"].sort()
    return out


def lle_key(args: argparse.Namespace, program: bytes) -> str:
    """Hash of what the LLE capture reads and of the scripts that make it (every `tools/*.py`, so
    an unrelated edit also captures again). The backup is too large to hash, so its size and
    modification time stand in."""
    code, sram = (args.fw_dir / f"bank0_{x}.bin" for x in ("CODE", "SRAM"))
    stat = args.ns4b.stat()
    h = hashlib.sha256(f"{args.note} {plb.KEY_TICKS} {stat.st_size} {stat.st_mtime_ns}".encode())
    for blob in (
        program,
        *(p.read_bytes() for p in (args.live, args.smp, args.eeprom, code, sram)),
        *(p.read_bytes() for p in sorted(plb.TOOLS.glob("*.py"))),
    ):
        h.update(hashlib.sha256(blob).digest())
    return h.hexdigest()


def measured(out: dict, lle: bytes, native: bytes, done: Path, key: str) -> dict:
    """The fit of one sound. A silent or short capture leaves a window without a figure: that is a
    failure, and the LLE capture is not marked for reuse."""
    got = fit(lle, native)
    if any(gain is None for gain, _ in got["windows"]):
        done.unlink(missing_ok=True)
        return {**out, "error": "a capture is silent or too short"}
    done.write_text(key, "utf-8")
    return {**out, **got}


def run(args: argparse.Namespace, member: str, cls: int) -> dict:  # pragma: no cover
    """Both sides for one sound."""
    name = Path(member).stem
    work = args.out / work_name(member)
    work.mkdir(parents=True, exist_ok=True)
    data = with_sound(args.base.read_bytes(), member)
    program = work / "solo.ns4p"
    program.write_bytes(data)
    bus, native, done = work / "smp_bus.f32", work / "native.f32", work / "lle.key"
    key = lle_key(args, data)
    commands = []
    if not (bus.exists() and done.exists() and done.read_text("utf-8") == key):
        done.unlink(missing_ok=True)
        bus.unlink(missing_ok=True)
        commands.append(plb.lle_command(args, program, "a", work))
    native.unlink(missing_ok=True)
    commands.append(plb.native_command(args, program, "a", native) + args.native_flag)
    out = {"sound": name, "class": cls}
    for cmd in commands:
        got = subprocess.run(cmd, cwd=plb.ROOT, capture_output=True, text=True, check=False)
        if got.returncode:
            out["error"] = (got.stderr.strip().splitlines() or [f"exit {got.returncode}"])[-1]
    (work / "smp_flash.npno").unlink(missing_ok=True)
    if "error" in out or not (bus.exists() and native.exists()):
        return {**out, "error": out.get("error", "a capture is missing")}
    return measured(out, bus.read_bytes(), native.read_bytes(), done, key)


def summary(records: list[dict]) -> list[str]:
    """One line per class (median and range of the gain per window), then one per sound."""
    lines = []
    good = [r for r in records if "error" not in r]
    for cls in sorted({r["class"] for r in good}):
        rows = [r for r in good if r["class"] == cls]
        cells = []
        for k in range(len(WINDOWS)):
            g = [r["windows"][k][0] for r in rows if r["windows"][k][0] is not None]
            cells.append(
                f"{statistics.median(g):+.2f} ({min(g):+.2f}..{max(g):+.2f})" if g else "--"
            )
        lines.append(f"class {cls:2d} n={len(rows):2d}: " + " | ".join(cells))
    for r in sorted(good, key=lambda r: (r["class"], r["sound"])):
        cells = ["--" if g is None else f"{g:+.2f}/{c:.2f}" for g, c in r["windows"]]
        lines.append(f"  class {r['class']:2d} {' '.join(cells)}  {r['sound']}")
    lines += [f"FAILED {r['sound']}: {r['error']}" for r in records if "error" in r]
    return lines


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - the sweep needs firmware
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--ns4b", type=Path, required=True)
    for flag in ("base", "fw-dir", "eeprom", "smp", "out"):
        ap.add_argument(f"--{flag}", type=Path, help="needed for the sweep")
    ap.add_argument(
        "--census", type=Path, help="only count the programs of a `program_sweep` JSONL file"
    )
    ap.add_argument("--live", type=Path, default=plb.ROOT / "target/release/sharc-live")
    ap.add_argument("--native", type=Path, default=plb.ROOT / "target/release/piano_layer_dry")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--note", type=int, default=60, help="key held on both sides")
    ap.add_argument("--only", default="", help="substring of the sound's archive path")
    ap.add_argument(
        "--native-flag", action="append", default=[], help="engine flag for the native side"
    )
    args = ap.parse_args(argv)
    if args.census:
        lines = args.census.read_text("utf-8").splitlines()
        print(json.dumps(census([json.loads(line) for line in lines])))
        return 0
    if not all((args.base, args.fw_dir, args.eeprom, args.smp, args.out)):
        ap.error("the sweep needs --base, --fw-dir, --eeprom, --smp and --out")
    for name in ("base", "ns4b", "fw_dir", "eeprom", "smp", "out", "live", "native"):
        setattr(args, name, getattr(args, name).resolve())
    jobs = [(m, c) for m, c in sounds(args.ns4b) if args.only in m]
    with ThreadPoolExecutor(args.workers) as pool:
        records = list(pool.map(lambda j: run(args, *j), jobs))
    (args.out / "sounds.jsonl").write_text("".join(json.dumps(r) + "\n" for r in records), "utf-8")
    print("\n".join(summary(records)))
    return 1 if any("error" in r for r in records) else 0


if __name__ == "__main__":
    sys.exit(main())
