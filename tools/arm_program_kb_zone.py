#!/usr/bin/env python3
"""Verify `kKbZone` offsets across all 7 layers and global FX flags via OS v1.66 ARM recall.

Patches the seven layer `kKbZone` 4-bit fields (Organ A/B, Piano A/B, Synth A/B/C) and the three
program-header global FX flag bits (`Edt_Com_kEffects{Cmp,Dly,Rvb}Global`, bits 47/48/49) into a
program, stores it in the EEPROM Store record (`arm_program_load.py`), boots the full machine so
the firmware recalls it, and reads back the edit value cells of every matching store.

    uv run --with unicorn --with capstone python tools/arm_program_kb_zone.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --eeprom .reference/lle166/arm/eeprom.bin \
        --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" \
        --csv docs/research/data/kb-zone-recall.csv

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import csv
import re
import sys
import zipfile
from pathlib import Path
from typing import NamedTuple

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import arm_program_fields as apf


class ProbeField(NamedTuple):
    name: str
    edit_id: int
    kind: str  # store kind ("organ", "piano", "synth", "any")
    layer_index: int | None  # index within sorted client layers of `kind`, or None for any store
    section: int  # payload byte offset of the section
    block_bit: int  # bit offset of the layer block inside the section
    field_bit: int  # bit offset of the field inside the layer block
    width: int
    value: int  # probe value written into the file

    @property
    def payload_bit(self) -> int:
        return self.section * 8 + self.block_bit + self.field_bit


KB_ZONE_RS = Path(__file__).resolve().parents[1] / "crates/nord-core/src/cbin/kb_zone.rs"


def rust_layer_offsets(path: Path = KB_ZONE_RS) -> list[tuple[int, int, int]]:
    """The `FIELDS` table of the Rust decoder: section byte, block bit, field bit per layer."""
    table = re.search(r"const FIELDS:[^=]*= \[(.*?)\];", path.read_text(encoding="utf-8"), re.S)
    rows = re.findall(r"\((\d+),\s*(\d+),\s*(\d+)\)", table[1]) if table else []
    if len(rows) != 7:
        raise ValueError(f"expected 7 FIELDS tuples in {path}, got {len(rows)}")
    return [(int(a), int(b), int(c)) for a, b, c in rows]


def default_fields(path: Path = KB_ZONE_RS) -> tuple[ProbeField, ...]:
    """The probe fields; the seven layer offsets are those of the Rust table."""
    layers = (
        ("organ_a_kb_zone", 0x161, "organ", 0, 1),
        ("organ_b_kb_zone", 0x161, "organ", 1, 2),
        ("piano_a_kb_zone", 0x14D, "piano", 0, 3),
        ("piano_b_kb_zone", 0x14D, "piano", 1, 4),
        ("synth_a_kb_zone", 0xF4, "synth", 0, 6),
        ("synth_b_kb_zone", 0xF4, "synth", 1, 7),
        ("synth_c_kb_zone", 0xF4, "synth", 2, 8),
    )
    kb = tuple(
        ProbeField(name, edit_id, kind, index, *offsets, 4, value)
        for (name, edit_id, kind, index, value), offsets in zip(
            layers, rust_layer_offsets(path), strict=True
        )
    )
    return kb + (
        ProbeField("cmp_global", 0x1A9, "any", None, 0, 0, 47, 1, 1),
        ProbeField("dly_global", 0x1AD, "any", None, 0, 0, 48, 1, 1),
        ProbeField("rvb_global", 0x1B9, "any", None, 0, 0, 49, 1, 1),
    )


# VERIFIED: edit ids and ranges (`kKbZone` is 0..=11, default 5; `kEffects{Cmp,Dly,Rvb}Global`
# are 0..=1, default 0) = `docs/research/arm-edit-params.csv`, checked by
# `tools/tests/test_arm_program_kb_zone.py::test_edit_ids_match_firmware_table`.
# The seven layer offsets are read from `crates/nord-core/src/cbin/kb_zone.rs`.
# Flag bits 47..49 follow `cbin/program_flags.rs`.
DEFAULT_FIELDS: tuple[ProbeField, ...] = default_fields()


def read_bits(payload: bytes, pos: int, width: int) -> int:
    value = 0
    for i in range(pos, pos + width):
        value = (value << 1) | ((payload[i >> 3] >> (7 - (i & 7))) & 1)
    return value


def patch_program(program: bytes, fields: tuple[ProbeField, ...] = DEFAULT_FIELDS) -> bytes:
    """Return `program` with every probe field written at its payload bit offset."""
    out = bytearray(program)
    for f in fields:
        apf.put_bits(out, f.payload_bit, f.width, f.value)
    return bytes(out)


def check_results(
    got: dict[str, list[int]], fields: tuple[ProbeField, ...] = DEFAULT_FIELDS
) -> list[dict[str, object]]:
    """Compare recalled values against each field's written value."""
    rows: list[dict[str, object]] = []
    for f in fields:
        vals = sorted(set(got.get(f.name, [])))
        match = int(vals == [f.value])
        rows.append(
            {
                "field": f.name,
                "edit_id": f"{f.edit_id:#x}",
                "section": f.section,
                "block_bit": f.block_bit,
                "field_bit": f.field_bit,
                "bit": f.payload_bit,
                "width": f.width,
                "written": f.value,
                "recalled_values": ";".join(str(v) for v in vals),
                "match": match,
            }
        )
    return rows


def recall_fields(
    ns: argparse.Namespace, fields: tuple[ProbeField, ...] = DEFAULT_FIELDS
) -> dict[str, list[int]]:  # pragma: no cover - local firmware
    import arm_edit_capture as cap
    import arm_program_load as pl
    import arm_screens as sc
    import fx_clients as fxc
    import unicorn.arm_const as uc_arm

    with zipfile.ZipFile(ns.ns4b) as zf:
        raw_prog = zf.read(ns.program)
    program = patch_program(raw_prog, fields)

    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    seen_stores: set[int] = set()

    def on_get(uc, *_):
        seen_stores.add(uc.reg_read(uc_arm.UC_ARM_REG_R0))

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_get, begin=apf.VALUE_GETTER, end=apf.VALUE_GETTER)
    session.load_eeproms(pl.build_image(ns.eeprom.read_bytes(), program, "KbZoneProbe"))
    session.boot()
    session.run(ns.ticks)

    found = cap.find_stores(emu)
    all_stores = set(seen_stores)
    all_stores.update(fxc.scan_word(emu, fxc.UNIT_VTABLE))
    all_stores.update(s.address for s in found)

    by_kind: dict[str, list[int]] = {}
    for kind in ("organ", "piano", "synth"):
        by_kind[kind] = sorted({s.layer for s in found if s.kind == kind})

    got: dict[str, list[int]] = {}
    for f in fields:
        if f.kind == "any":
            wanted = sorted(all_stores)
        else:
            clients = by_kind.get(f.kind, [])
            if f.layer_index is None or f.layer_index >= len(clients):
                got[f.name] = []
                continue
            target_layer = clients[f.layer_index]
            wanted = [s.address for s in found if s.kind == f.kind and s.layer == target_layer]
        vals: set[int] = set()
        for store in wanted:
            cell = cap.value_cell(emu, store, f.edit_id, 0)
            if cell:
                try:
                    vals.add(emu.read32(cell))
                except Exception:
                    continue
        got[f.name] = sorted(vals)
    return got


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--program", default="Program/Bank A/12dB Sweep.ns4p")
    ap.add_argument("--ticks", type=int, default=300)
    ap.add_argument("--csv", type=Path)
    ns = ap.parse_args(argv)

    got = recall_fields(ns)
    rows = check_results(got)
    ok = sum(int(r["match"]) for r in rows)
    for r in rows:
        print(
            f"{r['field']:<18} id={r['edit_id']:<6} bit={r['bit']:<5} "
            f"wrote={r['written']:<3} recalled={r['recalled_values'] or '-':<8} match={r['match']}"
        )
    print(f"{ok}/{len(rows)} fields matched")
    if ns.csv:
        ns.csv.parent.mkdir(parents=True, exist_ok=True)
        fieldnames = [
            "field",
            "edit_id",
            "section",
            "block_bit",
            "field_bit",
            "bit",
            "width",
            "written",
            "recalled_values",
            "match",
        ]
        with ns.csv.open("w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(fh, fieldnames=fieldnames)
            w.writeheader()
            w.writerows(rows)
    return 0 if ok == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
