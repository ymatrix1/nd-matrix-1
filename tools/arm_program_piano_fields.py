#!/usr/bin/env python3
"""Verify `0x0B` Piano layer block bitfields via the OS v1.66 ARM program recall.

Patches a Piano layer block (payload byte `180 + 13 = 193` for Layer A or `180 + 25 = 205` for
Layer B, tag `0x0B`) with distinct probe values for `kBank`, `kEntry`, `kVariation`, `kAcoustic`,
`kPedalNoise`, `kKbdTouch`, `kUnison`, `kDynComp`, and `kEq`, stores the program in the EEPROM
Store record (`arm_program_load.py`), boots the full machine so the firmware recalls it, and reads
back the `Edt_Pno_*` value cells of the Piano unit stores.

    uv run --with unicorn --with capstone python tools/arm_program_piano_fields.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --eeprom .reference/lle166/arm/eeprom.bin \
        --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" \
        --csv docs/research/data/piano-file-fields-recall.csv

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import csv
import sys
import zipfile
from pathlib import Path
from typing import NamedTuple

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import arm_program_fields as apf

# Payload byte offset of the `0x0B` Piano layer block (inside the `0x0C` slice at payload+180).
PIANO_BLOCK_OFFSETS: dict[str, int] = {
    "piano_a": 180 + 13,
    "piano_b": 180 + 25,
}


class PianoField(NamedTuple):
    name: str
    edit_id: int
    bit: int  # bit offset inside the 12-byte (96-bit) `0x0B` block
    width: int
    value: int  # probe value written into the file


# VERIFIED (`docs/research/arm-edit-params.csv`): edit ids of `Edt_Pno_*`.
PIANO_FIELDS: tuple[PianoField, ...] = (
    PianoField("kBank", 0x153, 18, 3, 3),  # Clav
    PianoField("kEntry", 0x154, 21, 5, 7),
    PianoField("kVariation", 0x155, 26, 2, 2),
    PianoField("kAcoustic", 0x157, 60, 2, 2),  # soft release bit only (default 1 = string res)
    PianoField("kPedalNoise", 0x158, 62, 1, 0),  # cleared from default 1
    PianoField("kKbdTouch", 0x159, 63, 2, 2),  # Light (default 1 = Medium)
    PianoField("kUnison", 0x15D, 65, 2, 2),
    PianoField("kDynComp", 0x15E, 67, 2, 3),
    PianoField("kEq", 0x15C, 70, 3, 5),
)


def patch_piano_block(
    program: bytes, block_byte: int, fields: tuple[PianoField, ...] = PIANO_FIELDS
) -> bytes:
    """Returns `program` with `fields` written into the `0x0B` block at `block_byte`."""
    if program[apf.HEADER + block_byte] != 0x0B:
        raise ValueError(f"expected 0x0B Piano block tag at payload+{block_byte}")
    out = bytearray(program)
    base_bit = block_byte * 8
    for f in fields:
        apf.put_bits(out, base_bit + f.bit, f.width, f.value)
    return bytes(out)


def check_results(
    got: dict[str, list[int]],
    fields: tuple[PianoField, ...] = PIANO_FIELDS,
    baseline: dict[str, list[int]] | None = None,
) -> list[dict]:
    """Compare recalled values with each field's probe value.

    When `baseline` (an unpatched control run) is provided, a row only matches if the probe value
    appears in `got` and was not already the sole value in `baseline` (preventing false positives
    when a layer already holds the probe value, such as `kPedalNoise=0` on Felt Upright Layer B).
    """
    rows = []
    for f in fields:
        vals = sorted(set(got.get(f.name, [])))
        base_vals = sorted(set(baseline.get(f.name, []))) if baseline is not None else None
        matched = f.value in vals
        if matched and base_vals is not None:
            matched = f.value not in base_vals
        rows.append(
            {
                "field": f.name,
                "edit_id": f"{f.edit_id:#x}",
                "bit": f.bit,
                "width": f.width,
                "written": f.value,
                "recalled_values": ";".join(str(v) for v in vals),
                "match": int(matched),
            }
        )
    return rows


def recall_piano(ns: argparse.Namespace) -> dict[str, list[int]]:  # pragma: no cover - local fw
    import arm_edit_capture as cap
    import arm_program_load as pl
    import arm_screens as sc
    import fx_clients as fxc

    with zipfile.ZipFile(ns.ns4b) as zf:
        raw_prog = zf.read(ns.program)
    program = patch_piano_block(raw_prog, PIANO_BLOCK_OFFSETS[ns.layer])

    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    session.load_eeproms(pl.build_image(ns.eeprom.read_bytes(), program, "PnoProbe"))
    session.boot()
    session.run(ns.ticks)
    stores = set(fxc.scan_word(emu, fxc.UNIT_VTABLE))
    stores.update(s.address for s in cap.find_stores(emu))

    got: dict[str, list[int]] = {}
    for f in PIANO_FIELDS:
        vals: set[int] = set()
        for store in sorted(stores):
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
    ap.add_argument("--program", default="Program/Bank A/Felt Upright.ns4p")
    ap.add_argument("--layer", choices=tuple(PIANO_BLOCK_OFFSETS), default="piano_a")
    ap.add_argument("--ticks", type=int, default=300)
    ap.add_argument("--csv", type=Path)
    ns = ap.parse_args(argv)

    got = recall_piano(ns)
    rows = check_results(got)
    ok = sum(r["match"] for r in rows)
    for r in rows:
        print(
            f"{r['field']:<14} id={r['edit_id']:<6} bit={r['bit']:<3} w={r['width']} "
            f"wrote={r['written']:<4} recalled={r['recalled_values']:<10} match={r['match']}"
        )
    print(f"{ok}/{len(rows)} Piano fields matched")
    if ns.csv:
        ns.csv.parent.mkdir(parents=True, exist_ok=True)
        with ns.csv.open("w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(
                fh,
                fieldnames=[
                    "field",
                    "edit_id",
                    "bit",
                    "width",
                    "written",
                    "recalled_values",
                    "match",
                ],
            )
            w.writeheader()
            w.writerows(rows)
    return 0 if ok == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
