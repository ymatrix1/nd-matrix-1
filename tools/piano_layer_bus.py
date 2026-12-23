#!/usr/bin/env python3
r"""Piano layers A and B of every two-layer program: the LLE layer bus against the native voices.

For each program with both piano layers enabled, three copies with one layer enabled (checksum
refreshed) go through both sides: `a` (layer A), `b` (layer B) and `m`, the control, with layer
B's settings block moved into layer A's slot. The sides are:

* LLE: the emulated ARM recalls it, one note is held and the SMP layer bus is tapped
  (`arm_dsp_live.py --bus-tap`, bus `0x9404E` layer A, `0x9405A` layer B);
* native: `piano_layer_dry` renders the same layer of the same bytes before level and FX.

The held-window level of each side gives `gap = LLE - native` per run. `gap(b) - gap(a)` compares
two different sounds, so it mixes any per-sound error with any layer effect; `gap(b) - gap(m)`
plays one sound with one set of settings on both layers and is the layer effect alone. One JSON
line per program and run (numbers only). Scratch copies of the sound are deleted after each run.

    cargo build --release -p nord-sharc --bin sharc-live
    cargo build --release -p nord-tools --bin piano_layer_dry
    uv run --with unicorn --with capstone python tools/piano_layer_bus.py \
        --programs factory_programs/Program --ns4b B.ns4b --fw-dir target/fw_unpacked \
        --eeprom target/oled/eeprom.bin --smp target/oracle/smp.bin --out target/layer-bus
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import statistics
import struct
import subprocess
import sys
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import arm_piano_bind as pb
import smp_bus_levels

LAYERS = {"a": "layer_a", "b": "layer_b"}
#: run -> the layer slot it plays on (`m` is layer B's settings on layer A).
RUNS = {"a": "a", "b": "b", "m": "a"}
#: Byte offset of each layer's settings block in the piano section, and its length. VERIFIED:
#: `cbin/piano_preset.rs` unpacks layer A at bit 104 and layer B at bit 200; FX A starts at 296.
BLOCK_AT, BLOCK_LEN = {"a": 13, "b": 25}, 12
#: `CBIN` header checksum: little endian CRC-32 of the bytes from `0x2C`. VERIFIED:
#: `cbin/checksum.rs`, 937 of 937 factory files.
CHECKSUM_AT, CHECKSUM_FROM = 0x18, 0x2C
#: ARM ticks the key is held. EMPIRICAL: about 12,900 bus frames, past the 0.2375 s window
#: (`program_rank_chain.BUS_KEY_TICKS`).
KEY_TICKS = 6_500
TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent


def two_layers(program: bytes) -> bool:
    """Both piano layers enabled."""
    return all(v["enabled"] for v in pb.program_piano_layers(program).values())


def solo(program: bytes, run_name: str) -> bytes:
    """The one-layer copy of `program` for `run_name` (`a`, `b` or `m`), checksum refreshed."""
    other = LAYERS["b" if RUNS[run_name] == "a" else "a"]
    bit = pb.ENABLE_BIT[other]
    out = bytearray(program)
    if run_name == "m":
        a, b = (pb.CBIN_HEADER + pb.PIANO_BLOCK[0] + BLOCK_AT[x] for x in "ab")
        out[a : a + BLOCK_LEN] = program[b : b + BLOCK_LEN]
    out[pb.CBIN_HEADER + pb.PIANO_BLOCK[0] + bit // 8] &= 0xFF ^ (0x80 >> bit % 8)
    struct.pack_into("<I", out, CHECKSUM_AT, zlib.crc32(out[CHECKSUM_FROM:]))
    return bytes(out)


def lle_command(args: argparse.Namespace, program: Path, layer: str, work: Path) -> list[str]:
    bus = smp_bus_levels.LAYER_BUS[layer.upper()]
    return [
        sys.executable, str(TOOLS / "arm_dsp_live.py"),
        str(args.fw_dir / "bank0_CODE.bin"), str(args.fw_dir / "bank0_SRAM.bin"),
        "--eeprom", str(args.eeprom), "--program", str(program), "--live", str(args.live),
        "--poll-advance", "64", "--ns4b", str(args.ns4b), "--piano-bind", str(args.ns4b),
        "--chip", f"SMP:0=smp={args.smp}", "--log", str(work), "--out", str(work / "run.json"),
        "--key", str(args.note), "--key-ticks", str(KEY_TICKS), "--bus-tap", hex(bus), "--bus-side",
    ]  # fmt: skip


def native_command(args: argparse.Namespace, program: Path, layer: str, out: Path) -> list[str]:
    return [
        str(args.native), str(args.ns4b), str(program), layer, str(out),
        "--note", str(args.note),
    ]  # fmt: skip


def measure(path: Path) -> dict:
    """Levels of a bus file, all `None` when it is missing."""
    if not path.exists():
        return {"peak_db": None, "held_rms_db": None}
    return smp_bus_levels.bus_levels(path.read_bytes())


def record(program: str, layer: str, lle: dict, native: dict) -> dict:
    """One output line; `gap_db` is `None` when a side has no held level."""
    a, b = lle.get("held_rms_db"), native.get("held_rms_db")
    gap = None if a is None or b is None else a - b
    return {"program": program, "layer": layer, "lle": lle, "native": native, "gap_db": gap}


def compare(layer_b: Path, moved: Path) -> dict:
    """Layer B's bus and voices against the control's: the same bytes, and the residual in dB."""
    out = {}
    for side, name in (("lle", "smp_bus.f32"), ("native", "native.f32")):
        x, y = ((d / name).read_bytes() if (d / name).exists() else b"" for d in (layer_b, moved))
        n = min(len(x), len(y)) // 4
        u, v = (struct.unpack(f"<{n}f", d[: 4 * n]) for d in (x, y))
        err = sum((p - q) ** 2 for p, q in zip(u, v, strict=True))
        ref = sum(q * q for q in v)
        out[f"{side}_identical"] = bool(x) and x == y
        out[f"{side}_residual_db"] = 10 * math.log10(err / ref) if err and ref else None
    return out


def deltas(records: list[dict], against: str) -> dict[str, float]:
    """`gap(b) - gap(against)` of every program where both have a gap."""
    gaps: dict[str, dict[str, float | None]] = {}
    for r in records:
        gaps.setdefault(r["program"], {})[r["layer"]] = r["gap_db"]
    return {
        p: g["b"] - g[against]
        for p, g in gaps.items()
        if g.get("b") is not None and g.get(against) is not None
    }


def silent(r: dict) -> bool:
    """Both captures exist and hold only zeros. A missing capture, or sound on one side only, is
    not silence."""
    return all(r[s].get("frames") and r[s].get("peak_db") is None for s in ("lle", "native"))


def summary(records: list[dict], tolerance_db: float) -> list[str]:
    """Both comparisons (spread and programs past `tolerance_db`), whether the control differs from
    layer A, the spread of the gap itself and the byte identity counts of the runs with sound."""
    programs = sorted({r["program"] for r in records})
    lines = [f"programs: {len(programs)}"]
    for against, label in (("m", "same sound and settings"), ("a", "different sounds")):
        found = deltas(records, against)
        lines.append(f"gap(b) - gap({against}), {label}: {len(found)} measured")
        if found:
            values = sorted(found.values())
            lines.append(
                f"  median {statistics.median(values):+.2f} dB, "
                f"range {values[0]:+.2f} to {values[-1]:+.2f} dB"
            )
        past = {p: d for p, d in found.items() if abs(d) > tolerance_db}
        lines.append(f"  past +-{tolerance_db} dB: {len(past)}")
        worst = sorted(past.items(), key=lambda x: -abs(x[1]))
        lines += [f"    {p}: {d:+.2f} dB" for p, d in worst]
    gaps = {(r["program"], r["layer"]): r["gap_db"] for r in records}
    both = [p for p in programs if None not in (gaps.get((p, "a")), gaps.get((p, "m")))]
    other = sum(abs(gaps[p, "m"] - gaps[p, "a"]) > 0.01 for p in both)
    lines.append(f"gap(m) differs from gap(a) by more than 0.01 dB: {other} of {len(both)}")
    values = [gap for (_, run), gap in gaps.items() if run in LAYERS and gap is not None]
    if values:
        low, high = min(values), max(values)
        lines.append(
            f"LLE - native over the a and b runs with sound ({len(values)}): median "
            f"{statistics.median(values):+.2f} dB, range {low:+.2f} to {high:+.2f} dB"
        )
    control = [r for r in records if "lle_identical" in r]
    sounding = [r for r in control if r["gap_db"] is not None]
    for side in ("lle", "native"):
        same = sum(r[f"{side}_identical"] for r in sounding)
        lines.append(f"{side} b and m byte identical: {same} of {len(sounding)} with sound")
    unmeasured = [r for r in control if r["gap_db"] is None]
    quiet = [r for r in unmeasured if silent(r)]
    lines.append(f"controls silent on both sides, not counted: {len(quiet)}")
    lines += [
        f"  FAILED capture or one side silent: {r['program']}" for r in unmeasured if r not in quiet
    ]
    lines += [f"  not measured: {p}" for p in sorted(set(programs) - set(deltas(records, "m")))]
    return lines


def work_dir(out: Path, source: Path, run_name: str) -> Path:
    return out / f"{source.parent.name}__{source.stem}__{run_name}".replace(" ", "_")


def input_key(args: argparse.Namespace, program: bytes) -> str:
    """Hash of what a run reads: the program, the key, the renderers and the images. The backup is
    too large to hash, so its size and modification time stand in."""
    code, sram = (args.fw_dir / f"bank0_{x}.bin" for x in ("CODE", "SRAM"))
    stat = args.ns4b.stat()
    h = hashlib.sha256(f"{args.note} {KEY_TICKS} {stat.st_size} {stat.st_mtime_ns}".encode())
    for blob in (
        program,
        *(p.read_bytes() for p in (args.live, args.native, args.smp, args.eeprom, code, sram)),
    ):
        h.update(hashlib.sha256(blob).digest())
    return h.hexdigest()


def saved(done: Path, key: str) -> dict | None:
    """The record at `done` if it was measured from the inputs of `key`."""
    out = json.loads(done.read_text("utf-8")) if done.exists() else {}
    return out if out.get("inputs") == key else None


def run(args: argparse.Namespace, source: Path, run_name: str) -> dict:  # pragma: no cover
    """Both sides for one program and run."""
    name = f"{source.parent.name}/{source.stem}"
    work = work_dir(args.out, source, run_name)
    done = work / "record.json"
    data = solo(source.read_bytes(), run_name)
    key = input_key(args, data)
    if (kept := saved(done, key)) is not None:
        return kept
    work.mkdir(parents=True, exist_ok=True)
    program = work / "solo.ns4p"
    program.write_bytes(data)
    native = work / "native.f32"
    for stale in (done, native, work / "smp_bus.f32"):
        stale.unlink(missing_ok=True)
    slot = RUNS[run_name]
    failed = None
    for cmd in (
        lle_command(args, program, slot, work),
        native_command(args, program, slot, native),
    ):
        got = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=False)
        if got.returncode:
            failed = got.stderr.strip().splitlines()[-1:] or [f"exit {got.returncode}"]
    out = record(name, run_name, measure(work / "smp_bus.f32"), measure(native))
    out["inputs"] = key
    for scratch in ("smp_flash.npno", "solo.ns4p"):
        (work / scratch).unlink(missing_ok=True)
    if failed:
        return {**out, "error": failed[0]}
    done.write_text(json.dumps(out), "utf-8")
    return out


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    for flag in ("programs", "ns4b", "fw-dir", "eeprom", "smp", "out"):
        ap.add_argument(f"--{flag}", type=Path, required=True)
    ap.add_argument("--live", type=Path, default=ROOT / "target/release/sharc-live")
    ap.add_argument("--native", type=Path, default=ROOT / "target/release/piano_layer_dry")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--note", type=int, default=60, help="key held on both sides")
    ap.add_argument("--only", default="", help="substring of Bank/Name")
    ap.add_argument("--tolerance-db", type=float, default=1.0)
    args = ap.parse_args(argv)
    for name in ("programs", "ns4b", "fw_dir", "eeprom", "smp", "out", "live", "native"):
        setattr(args, name, getattr(args, name).resolve())
    programs = [
        p
        for p in sorted(args.programs.rglob("*.ns4p"))
        if args.only in f"{p.parent.name}/{p.stem}" and two_layers(p.read_bytes())
    ]
    jobs = [(p, run_name) for p in programs for run_name in RUNS]
    with ThreadPoolExecutor(args.workers) as pool:
        records = list(pool.map(lambda j: run(args, *j), jobs))
    for (source, run_name), r in zip(jobs, records, strict=True):
        if run_name == "m":
            r.update(compare(work_dir(args.out, source, "b"), work_dir(args.out, source, "m")))
    (args.out / "layers.jsonl").write_text("".join(json.dumps(r) + "\n" for r in records), "utf-8")
    print("\n".join(summary(records, args.tolerance_db)))
    return 1 if any("error" in r for r in records) else 0


if __name__ == "__main__":
    sys.exit(main())
