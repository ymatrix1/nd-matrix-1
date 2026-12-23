#!/usr/bin/env python3
"""Firmware recall of the stored KB Hold and pitch stick switches, per factory program.

Checks the bits `cbin/program_perf.rs` reads against what the firmware holds after it recalls the
program: the `.ns4p` goes into the Store record of the EEPROM image
(`arm_program_load.build_image`), the machine boots and the value cells of the layer stores are
read (`arm_edit_capture.find_stores` / `value_cell`), in layer order (client index).

    C=target/fw_unpacked
    python tools/arm_program_perf.py batch $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --ns4b "<backup>.ns4b" --select nondefault \
        --out docs/research/data/program-performance-recall.json
    python tools/arm_program_perf.py check "<backup>.ns4b" \
        docs/research/data/program-performance-recall.json

`--select nondefault` recalls every program that stores a value away from the firmware default
and every 12th of the others. `check` needs only the backup. Reads the local firmware only; the
output is derived numbers (never commit firmware).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

from arm_program_globals import PAYLOAD_START, RESULT_PREFIX, parse_result_line, read_bits

PIANO, SYNTH, ORGAN = 180 * 8, 327 * 8, 45 * 8
SYNTH_BLOCKS = (248, 656, 1064)


class Field(NamedTuple):
    name: str
    edit_id: int
    kind: str  # store kind that owns one value per layer; "any": one value per program
    bits: tuple[int, ...]  # payload bit of each layer
    width: int
    default: int  # firmware default (`arm-edit-params.csv`)


# VERIFIED (`docs/research/arm-edit-params.csv`): ids and defaults. Bits: `cbin/program_perf.rs`.
FIELDS = (
    Field("organ_pstick", 0x163, "any", (ORGAN + 76,), 1, 0),
    Field("piano_pstick", 0x14F, "piano", (PIANO + 120, PIANO + 216), 1, 0),
    Field("synth_pstick", 0xF6, "synth", tuple(SYNTH + b + 66 for b in SYNTH_BLOCKS), 1, 1),
    Field("synth_range", 0xF7, "synth", tuple(SYNTH + b + 67 for b in SYNTH_BLOCKS), 4, 1),
    Field("kb_hold", 0x100, "any", (SYNTH + 207,), 1, 0),
    Field("synth_hold_layer", 0xFC, "synth", tuple(SYNTH + b + 134 for b in SYNTH_BLOCKS), 1, 1),
)


def file_values(program: bytes) -> dict[str, list[int]]:
    """The values the decoder reads from a `.ns4p` file, per field, in layer order."""
    payload = program[PAYLOAD_START:]
    return {f.name: [read_bits(payload, p, f.width) for p in f.bits] for f in FIELDS}


def nondefault(program: bytes) -> bool:
    values = file_values(program)
    return any(v != f.default for f in FIELDS for v in values[f.name])


def select(programs: dict[str, bytes], mode: str, step: int = 12) -> list[str]:
    """Entries to recall: all, or the non-default ones plus every `step`-th of the rest."""
    names = sorted(programs)
    if mode == "all":
        return names
    odd = [n for n in names if nondefault(programs[n])]
    rest = [n for n in names if n not in set(odd)]
    return sorted(odd + rest[::step])


def compare(expected: dict[str, list[int]], recall: dict[str, list[int]]) -> list[str]:
    problems = []
    for f in FIELDS:
        got, want = recall.get(f.name, []), expected[f.name]
        ok = bool(got) and set(got) == set(want) if f.kind == "any" else got == want
        if not ok:
            problems.append(f"{f.name}: recalled {got} != file {want}")
    return problems


def read_programs(ns4b: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(ns4b) as archive:
        return {n: archive.read(n) for n in archive.namelist() if n.endswith(".ns4p")}


def check(programs: dict[str, bytes], results: dict[str, dict]) -> tuple[int, list[str]]:
    matching, problems = 0, []
    for entry, recall in sorted(results.items()):
        bad = compare(file_values(programs[entry]), recall)
        problems.extend(f"{entry}: {p}" for p in bad)
        matching += not bad
    return matching, problems


def summary(programs: dict[str, bytes], results: dict[str, dict], matching: int) -> str:
    odd = sum(1 for e in results if nondefault(programs[e]))
    return (
        f"{matching} of {len(results)} programs: recall equals the file bits "
        f"({odd} of them store a non-default value)"
    )


def recall_one(ns: argparse.Namespace) -> dict:  # pragma: no cover - needs the local firmware
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as aec
    import arm_program_load as pg
    import arm_screens as sc

    program = read_programs(ns.ns4b)[ns.program]
    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    session.load_eeproms(
        pg.build_image(ns.eeprom.read_bytes(), program, Path(ns.program).stem[:23])
    )
    session.boot()
    session.run(ns.ticks)
    stores = aec.find_stores(emu)
    out: dict[str, list[int]] = {}
    for f in FIELDS:
        by_client: dict[int, set[int]] = {}
        for store in stores:
            if f.kind != "any" and store.kind != f.kind:
                continue
            cell = aec.value_cell(emu, store.address, f.edit_id)
            if cell:
                by_client.setdefault(store.layer, set()).add(emu.read32(cell))
        if f.kind == "any":
            out[f.name] = sorted({v for vals in by_client.values() for v in vals})
        else:
            out[f.name] = [
                next(iter(by_client[c])) if len(by_client[c]) == 1 else -1
                for c in sorted(by_client)
            ]
    return out


def run_worker(ns: argparse.Namespace, entry: str) -> tuple[str, dict]:  # pragma: no cover
    cmd = [sys.executable, str(Path(__file__).resolve()), "recall", str(ns.image), str(ns.sram),
           "--eeprom", str(ns.eeprom), "--ns4b", str(ns.ns4b), "--program", entry,
           "--ticks", str(ns.ticks)]  # fmt: skip
    done = subprocess.run(cmd, capture_output=True, text=True, check=False)  # noqa: S603
    for line in done.stdout.splitlines():
        parsed = parse_result_line(line)
        if parsed is not None:
            return entry, parsed
    return entry, {"error": (done.stderr or done.stdout)[-300:]}


FORMAT_NOTE = (
    "per program: the values the firmware holds after recalling it (tools/arm_program_perf.py; "
    "one value per layer, or the distinct values for program-wide ids); derived numbers only"
)


def cmd_batch(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    programs = read_programs(ns.ns4b)
    results: dict[str, dict] = {}
    if ns.out.exists():
        results = json.loads(ns.out.read_text(encoding="utf-8"))["programs"]
    todo = [e for e in select(programs, ns.select) if "error" in results.get(e, {"error": 1})]
    print(f"{len(todo)} programs to recall, {ns.workers} workers", flush=True)
    with ThreadPoolExecutor(max_workers=ns.workers) as pool:
        for entry, res in pool.map(lambda e: run_worker(ns, e), todo):
            results[entry] = res
            print(entry, res, flush=True)
            ns.out.write_text(
                json.dumps({"format": FORMAT_NOTE, "programs": results}, sort_keys=True) + "\n",
                encoding="utf-8",
            )
    return report(programs, results)


def report(programs: dict[str, bytes], results: dict[str, dict]) -> int:
    matching, problems = check(programs, results)
    for p in problems:
        print("MISMATCH", p)
    print(summary(programs, results, matching))
    return int(bool(problems))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("recall", "batch"):
        p = sub.add_parser(name)
        p.add_argument("image", type=Path)
        p.add_argument("sram", type=Path)
        p.add_argument("--eeprom", type=Path, required=True)
        p.add_argument("--ns4b", type=Path, required=True)
        p.add_argument("--ticks", type=int, default=300)
        if name == "recall":
            p.add_argument("--program", required=True, help="archive member of the .ns4p")
        else:
            p.add_argument("--out", type=Path, required=True)
            p.add_argument("--workers", type=int, default=4)
            p.add_argument("--select", choices=["all", "nondefault"], default="nondefault")
    p = sub.add_parser("check")
    p.add_argument("ns4b", type=Path)
    p.add_argument("results", type=Path)
    ns = ap.parse_args(argv)
    if ns.cmd == "recall":  # pragma: no cover - needs the local firmware
        print(RESULT_PREFIX + json.dumps(recall_one(ns)), flush=True)
        return 0
    if ns.cmd == "batch":  # pragma: no cover - needs the local firmware
        return cmd_batch(ns)
    results = json.loads(ns.results.read_text(encoding="utf-8"))["programs"]
    return report(read_programs(ns.ns4b), results)


if __name__ == "__main__":
    sys.exit(main())
