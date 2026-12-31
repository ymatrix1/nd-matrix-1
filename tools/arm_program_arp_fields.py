#!/usr/bin/env python3
"""Verify the Synth arpeggiator mode bitfields of a `.ns4p` against ARM OS v1.66 recall.

Writes a distinct value into each field of `crates/nord-core/src/cbin/synth_arp.rs`
(`mode`, `kb_sync`, `range`, `direction`, `zigzag`, `mst_clk`) on all three synth layers of a
program, stores it in the EEPROM Store record, boots the ARM firmware so it recalls the program,
and reads back the recalled edit value cell for each `Edt_Syn_kArp*` parameter.

    uv run --with unicorn --with capstone python tools/arm_program_arp_fields.py \
        <CODE> <SRAM> --eeprom <eeprom.bin> --program <program.ns4p> \
        --variants 0,1 --out docs/research/data/synth-arp-fields-recall.csv

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import sys
from pathlib import Path
from typing import NamedTuple

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_synth_fields as sf
from arm_arp_flag_trace import set_bits


class ArpField(NamedTuple):
    name: str
    offset: int  # layer-relative bit offset in the 0x32 Synth Layer block
    width: int


# Layer-relative bit offsets from `crates/nord-core/src/cbin/synth_arp.rs`.
ARP_FIELDS: tuple[ArpField, ...] = (
    ArpField("mode", 136, 2),
    ArpField("kb_sync", 139, 1),
    ArpField("range", 140, 7),
    ArpField("direction", 171, 2),
    ArpField("zigzag", 173, 1),
    ArpField("mst_clk", 174, 1),
)
BY_FIELD = {f.name: f for f in ARP_FIELDS}

#: Edit parameter name for each field in `docs/research/arm-edit-params.csv`.
BY_NAME: dict[str, str] = {
    "mode": "Edt_Syn_kArpMode",
    "kb_sync": "Edt_Syn_kArpKbdSync",
    "range": "Edt_Syn_kArpRange",
    "direction": "Edt_Syn_kArpDir",
    "zigzag": "Edt_Syn_kArpZigZag",
    "mst_clk": "Edt_Syn_kArpClkEnable",
}

PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"


def edit_table(path: Path = PARAMS_CSV) -> dict[str, tuple[int, int, int]]:
    """Map each field name to `(edit_id, low, high)` from the edit parameter table."""
    rows: dict[str, tuple[int, int, int]] = {}
    with path.open(newline="") as f:
        for row in csv.reader(f):
            if len(row) > 5 and row[3].startswith("Edt_Syn_kArp"):
                rows[row[3]] = (int(row[1], 0), int(row[4]), int(row[5]))
    return {field: rows[name] for field, name in BY_NAME.items()}


def chosen_value(low: int, high: int, variant: int, layer: int, name: str) -> int:
    """Deterministic value in `low..=high` from a hash of `(name, layer, variant)`."""
    digest = hashlib.sha256(f"{name}/{layer}/{variant}".encode()).digest()
    return low + int.from_bytes(digest[:4], "big") % (high - low + 1)


def plan(table: dict[str, tuple[int, int, int]], variant: int) -> dict[tuple[int, str], int]:
    """Map `(layer, field)` to the raw value written for `variant`."""
    out: dict[tuple[int, str], int] = {}
    for field in ARP_FIELDS:
        _, low, high = table[field.name]
        top = (1 << field.width) - 1
        for layer in range(3):
            out[layer, field.name] = chosen_value(low, min(high, top), variant, layer, field.name)
    return out


def patch(program: bytes, values: dict[tuple[int, str], int]) -> bytes:
    """Return `program` with every planned arpeggiator field written MSB-first."""
    for (layer, name), value in values.items():
        field = BY_FIELD[name]
        bit = sf.NS4P_SYNTH_OFFSET * 8 + sf.LAYER_BASES[layer] + field.offset
        program = set_bits(program, bit, field.width, value & ((1 << field.width) - 1))
    return program


def report(out: Path, rows: list[tuple[int, int, str, int, list[int]]]) -> int:
    """Write every `(variant, layer, field, written, recalled_values)` row to CSV.

    Returns 1 if any row does not match (missing cell or disagreeing stores), 0 otherwise.
    """
    wrong = 0
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["variant", "layer", "field", "written", "recalled", "match"])
        for variant, layer, name, written, got in rows:
            text = "/".join(str(v) for v in sorted(set(got)))
            match = int(text == str(written))
            w.writerow([variant, "ABC"[layer], name, written, text, match])
            wrong += not match
    if wrong:
        print(f"{wrong} values differ, see {out}", file=sys.stderr)
    return int(bool(wrong))


def run_variant(
    image: Path,
    sram: Path,
    eeprom: bytes,
    base_program: bytes,
    table: dict[str, tuple[int, int, int]],
    variant: int,
    ticks: int,
) -> list[tuple[int, int, str, int, list[int]]]:  # pragma: no cover - needs the local firmware
    import arm_edit_capture as aec
    import arm_program_load as pg
    import arm_screens as sc

    values = plan(table, variant)
    program = patch(base_program, values)
    session = sc.Session(image, sram)
    session.load_eeproms(pg.build_image(eeprom, program, f"ArpProbe{variant}"))
    session.boot()
    session.run(ticks)
    emu = session.emu
    stores = [s for s in aec.find_stores(emu) if s.kind == "synth"]
    clients = sorted({s.layer for s in stores})
    rows: list[tuple[int, int, str, int, list[int]]] = []
    for (layer, name), written in sorted(values.items()):
        got: list[int] = []
        for store in (s for s in stores if s.layer == clients[layer]):
            cell = aec.value_cell(emu, store.address, table[name][0])
            if cell:
                raw = emu.read32(cell)
                got.append(raw - (1 << 32) if raw >> 31 else raw)
        rows.append((variant, layer, name, written, got))
    return rows


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--variants", default="0,1", help="comma-separated variant numbers")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--ticks", type=int, default=300)
    ns = ap.parse_args(argv)

    table = edit_table()
    eeprom = ns.eeprom.read_bytes()
    base_program = ns.program.read_bytes()
    variants = [int(v.strip()) for v in ns.variants.split(",") if v.strip()]
    all_rows: list[tuple[int, int, str, int, list[int]]] = []
    for variant in variants:
        all_rows.extend(
            run_variant(ns.image, ns.sram, eeprom, base_program, table, variant, ns.ticks)
        )
    rc = report(ns.out, all_rows)
    matched = sum(
        int("/".join(str(v) for v in sorted(set(got))) == str(written))
        for _, _, _, written, got in all_rows
    )
    print(f"{matched}/{len(all_rows)} values matched")
    return rc


if __name__ == "__main__":
    sys.exit(main())
