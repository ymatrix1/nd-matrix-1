#!/usr/bin/env python3
"""Trace GLOBAL effect flag edit ids (`0x1A9`, `0x1AD`, `0x1B9`) during OS v1.66 recall.

`tools/arm_program_globals.py` checks `Edt_Com_kEffectsRvbGlobal` (`0x1B9`, bit 49) via
`arm_edit_capture.value_cell`. That does not reach `Edt_Com_kEffectsCmpGlobal` (`0x1A9`, bit 47)
or `Edt_Com_kEffectsDlyGlobal` (`0x1AD`, bit 48) because no FX unit store exposes a value cell for
them.

This tool tests both recall hooks and `Buffer_kMultiCom` boot registration on OS v1.66:

* `0xC00D051C` (`STORE_SETTER`) and `0xC011AED0` (secondary store setter)
* `0xC00D04D0` (`VALUE_GETTER`)
* `0xC00D1948` (store notification helper)
* `0xC00F0524` (listener bitmask registration)
* `0xC00F0A28` (`Buffer_kMultiCom` parameter table registration)
* `arm_edit_capture.value_cell` across all `fx_clients.UNIT_VTABLE` stores

Reads the local firmware and factory backup only. The CSV output contains only derived numbers
(edit ids, hit counts, bit values, registration indices, and widths) — never firmware bytes or
disassembly.
"""

from __future__ import annotations

import argparse
import csv
import io
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple

PAYLOAD_START = 0x30
# VERIFIED (run, OS v1.66): runtime hooks used to trace global FX flag dispatch during recall.
STORE_SETTER = 0xC00D051C
SECONDARY_SETTER = 0xC011AED0
VALUE_GETTER = 0xC00D04D0
NOTIFY_HELPER = 0xC00D1948
MASK_REGISTER = 0xC00F0524
PARAM_REGISTER = 0xC00F0A28
MULTICOM_TABLE = 0x90C90610

CSV_FIELDS = (
    "program",
    "field",
    "edit_id",
    "bit",
    "file_bit",
    "reg_index",
    "reg_width",
    "setter_hits",
    "setter_values",
    "secondary_setter_hits",
    "getter_hits",
    "notify_hits",
    "mask_hits",
    "fx_unit_cells",
    "fx_unit_values",
)

DEFAULT_PROGRAMS = (
    "Program/Bank A/12dB Sweep.ns4p",
    "Program/Bank A/The Long Dark Whl.ns4p",
    "Program/Bank D/Calling Whl.ns4p",
    "Program/Bank C/Bounce Clav.ns4p",
)


class FlagSpec(NamedTuple):
    name: str
    edit_id: int
    bit: int


# VERIFIED (`docs/research/arm-edit-params.csv`): edit ids.
# Bit positions: `crates/nord-core/src/cbin/program_flags.rs` (`FIRST_BIT = 47`, `REVERB_BIT = 49`).
FLAGS = (
    FlagSpec("cmp_global", 0x1A9, 47),
    FlagSpec("dly_global", 0x1AD, 48),
    FlagSpec("rvb_global", 0x1B9, 49),
)
TARGET_IDS = {f.edit_id for f in FLAGS}


def read_bit(payload: bytes, pos: int) -> int:
    """Read a single MSB-first bit from an 820-byte program payload."""
    return (payload[pos >> 3] >> (7 - (pos & 7))) & 1


def file_bits(program: bytes) -> dict[str, int]:
    """Return the bit value read by `program_flags.rs` for each global FX flag."""
    payload = program[PAYLOAD_START:]
    return {f.name: read_bit(payload, f.bit) for f in FLAGS}


def format_int_set(values: set[int] | list[int]) -> str:
    """Format a deduplicated sorted integer list for CSV output."""
    return ";".join(str(v) for v in sorted(set(values)))


def parse_int_set(text: str) -> list[int]:
    """Parse a semicolon-separated integer list from CSV output."""
    if not text:
        return []
    return [int(part) for part in text.split(";")]


def format_csv(rows: list[dict[str, object]]) -> str:
    """Serialize trace rows deterministically to CSV."""
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=CSV_FIELDS, lineterminator="\n")
    writer.writeheader()
    for row in rows:
        writer.writerow(row)
    return buf.getvalue()


def check_rows(rows: list[dict[str, str]]) -> list[str]:
    """Validate derived trace rows without requiring the local firmware."""
    problems: list[str] = []
    if not rows:
        return ["no rows in trace CSV"]
    for row in rows:
        field = row["field"]
        file_bit = int(row["file_bit"])
        reg_index = int(row["reg_index"])
        reg_width = int(row["reg_width"])
        if reg_width != 1:
            problems.append(f"{row['program']} {field}: reg_width={reg_width} != 1")
        expected_idx = {"cmp_global": 28, "dly_global": 29, "rvb_global": 30}.get(field)
        if expected_idx is not None and reg_index != expected_idx:
            problems.append(f"{row['program']} {field}: reg_index={reg_index} != {expected_idx}")
        if field == "rvb_global":
            setter_vals = parse_int_set(row["setter_values"])
            unit_vals = parse_int_set(row["fx_unit_values"])
            if setter_vals != [file_bit]:
                problems.append(
                    f"{row['program']} rvb_global: setter_values={setter_vals} != [{file_bit}]"
                )
            if unit_vals != [file_bit]:
                problems.append(
                    f"{row['program']} rvb_global: fx_unit_values={unit_vals} != [{file_bit}]"
                )
    return problems


def trace_one(
    image: Path,
    sram: Path,
    eeprom: Path,
    ns4b: Path,
    entry: str,
    ticks: int = 300,
) -> list[dict[str, object]]:  # pragma: no cover - needs the local firmware
    """Boot OS v1.66, recall one `.ns4p`, and collect hook counts and registration metadata."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as aec
    import arm_program_load as pg
    import arm_screens as sc
    import fx_clients as fxc
    import unicorn.arm_const as uc_arm

    with zipfile.ZipFile(ns4b) as archive:
        program = archive.read(entry)
    bits = file_bits(program)

    session = sc.Session(image, sram)
    emu = session.emu

    reg_index: dict[int, int] = {}
    reg_width: dict[int, int] = {}
    setter_hits: dict[int, int] = {eid: 0 for eid in TARGET_IDS}
    setter_vals: dict[int, set[int]] = {eid: set() for eid in TARGET_IDS}
    sec_setter_hits: dict[int, int] = {eid: 0 for eid in TARGET_IDS}
    getter_hits: dict[int, int] = {eid: 0 for eid in TARGET_IDS}
    notify_hits: dict[int, int] = {eid: 0 for eid in TARGET_IDS}
    mask_hits: dict[int, int] = {eid: 0 for eid in TARGET_IDS}

    def on_param_reg(uc, *_):
        if uc.reg_read(uc_arm.UC_ARM_REG_R0) != MULTICOM_TABLE:
            return
        eid = uc.reg_read(uc_arm.UC_ARM_REG_R1)
        if eid not in TARGET_IDS:
            return
        r3 = uc.reg_read(uc_arm.UC_ARM_REG_R3)
        sp = uc.reg_read(uc_arm.UC_ARM_REG_SP)
        try:
            p0 = emu.read32(sp)
            idx = emu.read32(p0)
            lo = emu.read32(r3)
            hi = emu.read32(r3 + 4)
        except Exception:
            return
        reg_index[eid] = idx
        reg_width[eid] = (hi - lo).bit_length() if hi >= lo else 0

    def on_setter(uc, *_):
        r2 = uc.reg_read(uc_arm.UC_ARM_REG_R2)
        r3 = uc.reg_read(uc_arm.UC_ARM_REG_R3)
        try:
            eid = emu.read32(r2)
        except Exception:
            return
        if eid in TARGET_IDS:
            setter_hits[eid] += 1
            setter_vals[eid].add(r3)

    def on_sec_setter(uc, *_):
        r2 = uc.reg_read(uc_arm.UC_ARM_REG_R2)
        try:
            eid = emu.read32(r2)
        except Exception:
            return
        if eid in TARGET_IDS:
            sec_setter_hits[eid] += 1

    def on_getter(uc, *_):
        r1 = uc.reg_read(uc_arm.UC_ARM_REG_R1)
        try:
            eid = emu.read32(r1)
        except Exception:
            return
        if eid in TARGET_IDS:
            getter_hits[eid] += 1

    def on_notify(uc, *_):
        sp = uc.reg_read(uc_arm.UC_ARM_REG_SP)
        try:
            eid = emu.read32(sp)
        except Exception:
            return
        if eid in TARGET_IDS:
            notify_hits[eid] += 1

    def on_mask(uc, *_):
        eid = uc.reg_read(uc_arm.UC_ARM_REG_R1)
        if eid in TARGET_IDS:
            mask_hits[eid] += 1

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_param_reg, begin=PARAM_REGISTER, end=PARAM_REGISTER)
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_setter, begin=STORE_SETTER, end=STORE_SETTER)
    emu.uc.hook_add(
        emu._u.UC_HOOK_CODE, on_sec_setter, begin=SECONDARY_SETTER, end=SECONDARY_SETTER
    )
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_getter, begin=VALUE_GETTER, end=VALUE_GETTER)
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_notify, begin=NOTIFY_HELPER, end=NOTIFY_HELPER)
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_mask, begin=MASK_REGISTER, end=MASK_REGISTER)

    session.load_eeproms(pg.build_image(eeprom.read_bytes(), program, Path(entry).stem[:23]))
    session.boot()
    session.run(ticks)

    unit_stores = fxc.scan_word(emu, fxc.UNIT_VTABLE)
    rows: list[dict[str, object]] = []
    for f in FLAGS:
        cell_count = 0
        cell_values: set[int] = set()
        for store in unit_stores:
            cell = aec.value_cell(emu, store, f.edit_id)
            if cell:
                try:
                    cell_values.add(emu.read32(cell))
                    cell_count += 1
                except Exception:
                    continue
        rows.append(
            {
                "program": entry,
                "field": f.name,
                "edit_id": f"0x{f.edit_id:x}",
                "bit": f.bit,
                "file_bit": bits[f.name],
                "reg_index": reg_index.get(f.edit_id, -1),
                "reg_width": reg_width.get(f.edit_id, 0),
                "setter_hits": setter_hits[f.edit_id],
                "setter_values": format_int_set(setter_vals[f.edit_id]),
                "secondary_setter_hits": sec_setter_hits[f.edit_id],
                "getter_hits": getter_hits[f.edit_id],
                "notify_hits": notify_hits[f.edit_id],
                "mask_hits": mask_hits[f.edit_id],
                "fx_unit_cells": cell_count,
                "fx_unit_values": format_int_set(cell_values),
            }
        )
    return rows


def cmd_trace(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    programs = ns.programs or list(DEFAULT_PROGRAMS)
    with ThreadPoolExecutor(max_workers=ns.workers) as pool:
        results = list(
            pool.map(
                lambda e: trace_one(ns.image, ns.sram, ns.eeprom, ns.ns4b, e, ns.ticks),
                programs,
            )
        )
    rows = [r for batch in results for r in batch]
    ns.out.parent.mkdir(parents=True, exist_ok=True)
    ns.out.write_text(format_csv(rows), encoding="utf-8")
    print(f"wrote {len(rows)} rows to {ns.out}")
    return 0


def cmd_check(ns: argparse.Namespace) -> int:
    with ns.csv.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))
    problems = check_rows(rows)
    for p in problems:
        print("MISMATCH", p)
    print(f"checked {len(rows)} rows: {len(problems)} problems")
    return int(bool(problems))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("trace")
    p.add_argument("image", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("--eeprom", type=Path, required=True)
    p.add_argument("--ns4b", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--ticks", type=int, default=300)
    p.add_argument("--workers", type=int, default=4)
    p.add_argument("--programs", nargs="*", default=None)
    p = sub.add_parser("check")
    p.add_argument("csv", type=Path)
    ns = ap.parse_args(argv)
    if ns.cmd == "trace":  # pragma: no cover - needs the local firmware
        return cmd_trace(ns)
    return cmd_check(ns)


if __name__ == "__main__":
    sys.exit(main())
