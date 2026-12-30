#!/usr/bin/env python3
"""Verify every `0x36` FX block bitfield we decode via the OS v1.66 ARM program recall.

Patches the Synth A FX block (payload byte `327 + 328 = 655`, tag `0x36`) with distinct probe
values for `mod2_type`, `delay_rate`, `delay_analog`, `delay_ping_pong`, `delay_filter_type`,
`reverb_color`, `reverb_type4`, and `amp_mode`, stores the program in the EEPROM Store record
(`arm_program_load.py`), boots the full machine so the firmware recalls it, and reads back the
`Edt_Effects_*` value cells of the FX unit stores.

    uv run --with unicorn --with capstone python tools/arm_program_fx_fields.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --eeprom .reference/lle166/arm/eeprom.bin \
        --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" \
        --csv docs/research/data/fx-file-fields-recall.csv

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

# Payload byte offset of the `0x36` FX block for each layer (Organ B, Piano A/B, Synth A/B/C).
FX_BLOCK_OFFSETS: dict[str, int] = {
    "organ_b": 45 + 80,
    "piano_a": 180 + 37,
    "piano_b": 180 + 92,
    "synth_a": 327 + 328,
    "synth_b": 327 + 383,
    "synth_c": 327 + 438,
}


class FxField(NamedTuple):
    name: str
    edit_id: int
    bit: int  # bit offset inside the 55-byte `0x36` block
    width: int
    value: int  # probe value written into the file
    # Optional `(bit_offset_in_block, width, value)` for split fields like `reverb_type4`.
    extra_bit: int | None = None
    extra_width: int = 0
    extra_value: int = 0


# VERIFIED (`docs/research/arm-edit-params.csv`): edit ids of `Edt_Effects_*`.
FX_FIELDS: tuple[FxField, ...] = (
    FxField("mod2_enabled", 0x19A, 76, 1, 1),
    FxField("mod2_type_raw", 0x19D, 139, 4, 9),  # Ensemble Mono
    FxField("delay_enabled", 0x1AC, 240, 1, 1),
    FxField("delay_rate_raw", 0x1AF, 242, 14, 0x2B40),  # top 7 bits = 86 (0x56)
    FxField("delay_analog", 0x1B2, 332, 1, 1),
    FxField("delay_ping_pong", 0x1B3, 333, 1, 1),
    FxField("delay_filter_type", 0x1B4, 334, 2, 3),  # Band-pass
    FxField("reverb_enabled", 0x1B8, 371, 1, 1),
    FxField("reverb_color", 0x1BB, 403, 2, 2),  # Bright
    # Split 4-bit reverb type: top 3 bits at 405..=407, low bit at 408 (top bit of amp_type_new).
    FxField("reverb_type4", 0x1BA, 405, 3, 0b101, extra_bit=408, extra_width=1, extra_value=1),
    FxField("amp_enabled", 0x19E, 143, 1, 1),
    FxField("amp_mode", 0x1A7, 413, 4, 5),  # Small
)


def patch_fx_block(
    program: bytes, block_byte: int, fields: tuple[FxField, ...] = FX_FIELDS
) -> bytes:
    """Returns `program` with `fields` written into the `0x36` block at `block_byte`."""
    if program[apf.HEADER + block_byte] != 0x36:
        raise ValueError(f"expected 0x36 FX block tag at payload+{block_byte}")
    out = bytearray(program)
    base_bit = block_byte * 8
    for f in fields:
        apf.put_bits(out, base_bit + f.bit, f.width, f.value)
        if f.extra_bit is not None:
            apf.put_bits(out, base_bit + f.extra_bit, f.extra_width, f.extra_value)
    return bytes(out)


def expected_value(f: FxField) -> int:
    if f.extra_bit is None:
        return f.value
    return (f.value << f.extra_width) | f.extra_value


def check_results(got: dict[str, list[int]], fields: tuple[FxField, ...] = FX_FIELDS) -> list[dict]:
    """Compare recalled values (across FX unit stores) with each field's expected value."""
    rows = []
    for f in fields:
        exp = expected_value(f)
        vals = sorted(set(got.get(f.name, [])))
        rows.append(
            {
                "field": f.name,
                "edit_id": f"{f.edit_id:#x}",
                "written": exp,
                "recalled_values": ";".join(str(v) for v in vals),
                "match": int(exp in vals),
            }
        )
    return rows


def recall_fx(ns: argparse.Namespace) -> dict[str, list[int]]:  # pragma: no cover - local firmware
    import arm_edit_capture as cap
    import arm_program_load as pl
    import arm_screens as sc
    import fx_clients as fxc

    with zipfile.ZipFile(ns.ns4b) as zf:
        raw_prog = zf.read(ns.program)
    program = patch_fx_block(raw_prog, FX_BLOCK_OFFSETS[ns.layer])

    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    session.load_eeproms(pl.build_image(ns.eeprom.read_bytes(), program, "FxProbe"))
    session.boot()
    session.run(ns.ticks)
    stores = set(fxc.scan_word(emu, fxc.UNIT_VTABLE))
    stores.update(s.address for s in cap.find_stores(emu))

    got: dict[str, list[int]] = {}
    for f in FX_FIELDS:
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
    ap.add_argument("--program", default="Program/Bank A/12dB Sweep.ns4p")
    ap.add_argument("--layer", choices=tuple(FX_BLOCK_OFFSETS), default="synth_a")
    ap.add_argument("--ticks", type=int, default=300)
    ap.add_argument("--csv", type=Path)
    ns = ap.parse_args(argv)

    got = recall_fx(ns)
    rows = check_results(got)
    ok = sum(r["match"] for r in rows)
    for r in rows:
        print(
            f"{r['field']:<20} id={r['edit_id']:<6} wrote={r['written']:<6} "
            f"recalled={r['recalled_values']} match={r['match']}"
        )
    print(f"{ok}/{len(rows)} FX fields matched")
    if ns.csv:
        with ns.csv.open("w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(
                fh, fieldnames=["field", "edit_id", "written", "recalled_values", "match"]
            )
            w.writeheader()
            w.writerows(rows)
    return 0 if ok == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
