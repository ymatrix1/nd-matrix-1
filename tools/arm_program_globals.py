#!/usr/bin/env python3
"""Firmware recall of the program-level GLOBAL effect and performance values, per factory program.

The decoder reads these at fixed program bits (`cbin/program_flags.rs`). This tool checks them
against what the firmware holds after it recalls the program (no poke, no bit flip): it puts the
`.ns4p` in the Store record of the EEPROM image (`arm_program_load.build_image`), boots the machine
collects the stores the handlers ask for values and reads their value cells of the edit ids
(`arm_edit_capture.value_cell`).

    C=target/fw_unpacked
    python tools/arm_program_globals.py batch $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --ns4b "<backup>.ns4b" --workers 4 \
        --out docs/research/data/program-globals-recall.json
    python tools/arm_program_globals.py check "<backup>.ns4b" \
        docs/research/data/program-globals-recall.json

`check` needs only the backup: it compares the committed recall values with the bits of each
program. Reads the local firmware only; the output is derived numbers (never commit firmware).
A recall takes about a minute of CPU.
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

PAYLOAD_START = 0x30
RESULT_PREFIX = "RESULT "
# VERIFIED (run): the value getter `(store, &{id, 0})` every edit handler
# calls; hooking it gives the stores that hold each id, the unit stores of the GLOBAL ids included.
VALUE_GETTER = 0xC00D04D0


class Field(NamedTuple):
    name: str
    edit_id: int
    bits: tuple[int, ...]  # payload bit of each instance, layer order
    width: int = 1


# VERIFIED (`docs/research/arm-edit-params.csv`): ids. Bit positions: `cbin/program_flags.rs` and
# `docs/research/program-globals.md`. Only Reverb GLOBAL is here: no handler asks for
# `Edt_Com_kEffects{Cmp,Dly}Global` (`0x1A9`, `0x1AD`) during a recall, so no value cell of them is
# reachable this way.
FIELDS = (Field("rvb_global", 0x1B9, (49,)),)


def read_bits(payload: bytes, pos: int, width: int) -> int:
    value = 0
    for i in range(pos, pos + width):
        value = (value << 1) | ((payload[i >> 3] >> (7 - (i & 7))) & 1)
    return value


def file_values(program: bytes) -> dict[str, list[int]]:
    """The values the decoder reads from a `.ns4p` file, per field, in instance order."""
    payload = program[PAYLOAD_START:]
    return {f.name: [read_bits(payload, p, f.width) for p in f.bits] for f in FIELDS}


def compare(expected: dict[str, list[int]], recall: dict[str, list[int]]) -> list[str]:
    """Mismatch lines. A field matches when every store that holds its id holds the file value."""
    problems = []
    for f in FIELDS:
        got = recall.get(f.name, [])
        want = expected[f.name]
        if not got or set(got) != set(want):
            problems.append(f"{f.name}: recalled {got} != file {want}")
    return problems


def check(ns4b: Path, results: dict[str, dict]) -> tuple[int, list[str]]:
    """`(matching programs, problem lines)` over the recalled programs."""
    matching, problems = 0, []
    with zipfile.ZipFile(ns4b) as archive:
        for entry, recall in sorted(results.items()):
            bad = compare(file_values(archive.read(entry)), recall)
            problems.extend(f"{entry}: {p}" for p in bad)
            matching += not bad
    return matching, problems


def summary(ns4b: Path, results: dict[str, dict], matching: int) -> str:
    totals: dict[str, int] = {}
    with zipfile.ZipFile(ns4b) as archive:
        for entry in results:
            for name, values in file_values(archive.read(entry)).items():
                totals[name] = totals.get(name, 0) + sum(1 for v in values if v)
    mix = ", ".join(f"{k} nonzero {v}" for k, v in totals.items())
    return f"{matching} of {len(results)} programs: recall equals the file bits ({mix})"


def parse_result_line(line: str) -> dict | None:
    if not line.startswith(RESULT_PREFIX):
        return None
    return json.loads(line[len(RESULT_PREFIX) :])


def select(programs: dict[str, bytes], mode: str, step: int = 12) -> list[str]:
    """Entries to recall: all, or the programs with a flag set plus every `step`-th of the rest."""
    names = sorted(programs)
    if mode == "all":
        return names
    on = [n for n in names if any(v for vs in file_values(programs[n]).values() for v in vs)]
    rest = [n for n in names if n not in set(on)]
    return sorted(on + rest[::step])


def recall_one(ns: argparse.Namespace) -> dict:  # pragma: no cover - needs the local firmware
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as aec
    import arm_program_load as pg
    import arm_screens as sc
    import fx_clients as fxc
    import unicorn.arm_const as uc_arm

    with zipfile.ZipFile(ns.ns4b) as archive:
        program = archive.read(ns.program)
    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    stores: set[int] = set()

    def on_get(uc, *_):
        stores.add(uc.reg_read(uc_arm.UC_ARM_REG_R0))

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_get, begin=VALUE_GETTER, end=VALUE_GETTER)
    session.load_eeproms(
        pg.build_image(ns.eeprom.read_bytes(), program, Path(ns.program).stem[:23])
    )
    session.boot()
    session.run(ns.ticks)
    # the Edt_Com_kEffects ids belong to the 12 FX unit objects (`fx_clients.py`)
    stores.update(fxc.scan_word(emu, fxc.UNIT_VTABLE))
    out: dict[str, list[int]] = {}
    for f in FIELDS:
        values: set[int] = set()
        for store in sorted(stores):
            cell = aec.value_cell(emu, store, f.edit_id)
            if cell:
                try:
                    values.add(emu.read32(cell))
                except Exception:  # unmapped: the object is not a store of this id
                    continue
        out[f.name] = sorted(values)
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


def cmd_batch(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    with zipfile.ZipFile(ns.ns4b) as archive:
        programs = {n: archive.read(n) for n in archive.namelist() if n.endswith(".ns4p")}
    entries = select(programs, ns.select)
    results: dict[str, dict] = {}
    if ns.out.exists():
        results = json.loads(ns.out.read_text(encoding="utf-8"))["programs"]
    todo = [e for e in entries if "error" in results.get(e, {"error": 1})][: ns.limit or None]
    print(f"{len(todo)} programs to recall, {ns.workers} workers", flush=True)
    with ThreadPoolExecutor(max_workers=ns.workers) as pool:
        for entry, res in pool.map(lambda e: run_worker(ns, e), todo):
            results[entry] = res
            print(entry, res, flush=True)
            ns.out.write_text(
                json.dumps({"format": FORMAT_NOTE, "programs": results}, sort_keys=True) + "\n",
                encoding="utf-8",
            )
    matching, problems = check(ns.ns4b, results)
    for p in problems:
        print("MISMATCH", p)
    print(summary(ns.ns4b, results, matching))
    return int(bool(problems))


FORMAT_NOTE = (
    "per program: the values the firmware holds after recalling it, per field of "
    "tools/arm_program_globals.py (the distinct values of all stores that hold the edit id); "
    "derived numbers only"
)


def cmd_check(ns: argparse.Namespace) -> int:
    results = json.loads(ns.results.read_text(encoding="utf-8"))["programs"]
    matching, problems = check(ns.ns4b, results)
    for p in problems:
        print("MISMATCH", p)
    print(summary(ns.ns4b, results, matching))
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
            p.add_argument("--limit", type=int, default=0)
            p.add_argument("--select", choices=["all", "flagged"], default="flagged")
    p = sub.add_parser("check")
    p.add_argument("ns4b", type=Path)
    p.add_argument("results", type=Path)
    ns = ap.parse_args(argv)
    if ns.cmd == "recall":  # pragma: no cover - needs the local firmware
        print(RESULT_PREFIX + json.dumps(recall_one(ns)), flush=True)
        return 0
    if ns.cmd == "batch":  # pragma: no cover - needs the local firmware
        return cmd_batch(ns)
    return cmd_check(ns)


if __name__ == "__main__":
    sys.exit(main())
