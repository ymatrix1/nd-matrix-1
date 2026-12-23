#!/usr/bin/env python3
"""Does the firmware read each Synth field of a `.ns4p` where the decoder reads it? (OQ7)

Writes a chosen value into every field of `ns4_synth_fields.FIELDS` on all three synth layers of
a factory program, puts it in the EEPROM Store record, boots the full machine so the firmware
recalls it, and reads the recalled edit value of each field. A field whose recalled value follows
the written one over the variants has its offset, width and sign confirmed by the firmware.

    python tools/arm_program_synth_fields.py <CODE> <SRAM> --eeprom target/oled/eeprom.bin \
        --program "A.ns4p" --variant 0 --out fields0.csv

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_synth_fields as sf
from arm_arp_flag_trace import set_bits

# VERIFIED (`docs/research/arm-edit-params.csv`): edit id, minimum and maximum of the value that
# holds each field. `legato` and `mono` are the two bits of the one firmware enum `kVoiceMode`.
EDITS: dict[str, tuple[int, int, int]] = {
    "source": (0xFA, 0, 1),
    "voice_mode": (0x101, 0, 2),
    "octave": (0xF5, -6, 6),
    "vibrato_mode": (0x104, 0, 5),
    "voice_priority": (0x102, 0, 2),
    "glide": (0x103, 0, 127),
    "unison": (0x12C, 0, 3),
    "vibrato_delay": (0x107, 1, 30),
    "osc_type": (0x125, 0, 3),
    "osc_category": (0x126, 0, 7),
    "osc_wave": (0x127, 0, 127),
    "pitch_fine": (0x129, -50, 50),
    "pitch_coarse": (0x12A, -24, 24),
    "osc_env_attack": (0x11F, 0, 127),
    "osc_env_decay": (0x120, 0, 127),
    "osc_env_release": (0x121, 0, 127),
    "osc_env_amt": (0x122, -60, 60),
    "osc_env_to_pitch": (0x123, 0, 1),
    "osc_env_velocity": (0x124, 0, 1),
    "lfo_target": (0x11A, 0, 3),
    "lfo_shape": (0x11B, 0, 4),
    "lfo_mst_clk": (0x11C, 0, 1),
    "amp_env_attack": (0x12E, 0, 127),
    "amp_env_decay": (0x12F, 0, 127),
    "amp_env_release": (0x130, 0, 127),
    "amp_env_velocity": (0x131, 0, 3),
}
#: Fields without a row above: their edit id is looked up by name in the edit table.
BY_NAME = {
    "filter_type": "Edt_Syn_kFltType",
    "filter_env_attack": "Edt_Syn_kFltEnvAtk",
    "filter_env_decay": "Edt_Syn_kFltEnvDcy",
    "filter_env_release": "Edt_Syn_kFltEnvRls",
    "filter_velocity": "Edt_Syn_kFltEnvVel",
    "filter_on": "Edt_Syn_kFltEnable",
    "vibrato_rate": "Edt_Syn_kVibRate",
    "vibrato_amount": "Edt_Syn_kVibAmt",
}
PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"
SKIPPED = ("is_osc_mode", "legato", "mono")
#: `is_osc_mode` is the edit value `kMode`; `legato` (`+77`) and `mono` (`+78`) are one 2 bit enum.
EXTRA = (sf.Field("source", "layer", 8, 1), sf.Field("voice_mode", "layer", 77, 2))
ALL_FIELDS = tuple(f for f in sf.FIELDS if f.name not in SKIPPED) + EXTRA
BY_FIELD = {f.name: f for f in ALL_FIELDS}


def edit_table(path: Path = PARAMS_CSV) -> dict[str, tuple[int, int, int]]:
    """`EDITS` plus the fields of `BY_NAME`, resolved in the edit parameter table."""
    rows = {}
    with path.open(newline="") as f:
        for row in csv.reader(f):
            if len(row) > 5 and row[3].startswith("Edt_Syn_"):
                rows[row[3]] = (int(row[1], 0), int(row[4]), int(row[5]))
    return EDITS | {field: rows[name] for field, name in BY_NAME.items()}


def chosen_value(low: int, high: int, variant: int, layer: int, name: str) -> int:
    """A value in `low..high` from a hash of the case, so no two fields follow the same pattern
    over layers and variants (`test_no_two_fields_share_a_value_pattern`)."""
    digest = hashlib.sha256(f"{name}/{layer}/{variant}".encode()).digest()
    return low + int.from_bytes(digest[:4], "big") % (high - low + 1)


def expected(field: str, written: int) -> int:
    """The edit value of a written file value. VERIFIED (this tool): the file stores the vibrato
    delay list position less one (`0.1 (raw + 1)` seconds); every other field is the edit value."""
    return written + 1 if field == "vibrato_delay" else written


def plan(table: dict[str, tuple[int, int, int]], variant: int) -> dict[tuple[int, str], int]:
    """`(layer, field)` to the value written."""
    out = {}
    for field in ALL_FIELDS:
        _, low, high = table[field.name]
        top = (1 << (field.width - 1)) - 1 if field.signed else (1 << field.width) - 1
        if field.name == "vibrato_delay":
            high -= 1  # the file value is the edit value less one
            low -= 1
        for layer in range(3):
            high_in = min(high, top)
            out[layer, field.name] = chosen_value(low, high_in, variant, layer, field.name)
    return out


def patch(program: bytes, values: dict[tuple[int, str], int]) -> bytes:
    """`program` with every planned field written (two's complement for signed fields)."""
    for (layer, name), value in values.items():
        field = BY_FIELD[name]
        base = (sf.LAYER_BASES if field.block == "layer" else sf.SOUND_BASES)[layer]
        bit = sf.NS4P_SYNTH_OFFSET * 8 + base + field.offset
        program = set_bits(program, bit, field.width, value & ((1 << field.width) - 1))
    return program


def report(out: Path, variant: int, recalled: list[tuple[int, str, int, list[int]]]) -> int:
    """Writes every `(layer, field, written, edit values)` row; 1 when any row does not match.

    A field with no value cell, or with stores that disagree, is a mismatch."""
    wrong = 0
    with out.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["variant", "layer", "field", "written", "recalled", "match"])
        for layer, name, written, got in recalled:
            text = "/".join(str(v) for v in sorted(set(got)))
            match = int(text == str(expected(name, written)))
            w.writerow([variant, "ABC"[layer], name, written, text, match])
            wrong += not match
    if wrong:
        print(f"{wrong} values differ, see {out}", file=sys.stderr)
    return int(bool(wrong))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--variant", type=int, default=0)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--ticks", type=int, default=300)
    ns = ap.parse_args(argv)
    import arm_edit_capture as aec
    import arm_program_load as pg
    import arm_screens as sc

    table = edit_table()
    values = plan(table, ns.variant)
    program = patch(ns.program.read_bytes(), values)
    session = sc.Session(ns.image, ns.sram)
    session.load_eeproms(pg.build_image(ns.eeprom.read_bytes(), program, "OQ7 fields"))
    session.boot()
    session.run(ns.ticks)
    emu = session.emu
    stores = [s for s in aec.find_stores(emu) if s.kind == "synth"]
    clients = sorted({s.layer for s in stores})
    recalled = []
    for (layer, name), written in sorted(values.items()):
        got = []
        for store in (s for s in stores if s.layer == clients[layer]):
            cell = aec.value_cell(emu, store.address, table[name][0])
            if cell:
                raw = emu.read32(cell)
                got.append(raw - (1 << 32) if raw >> 31 else raw)
        recalled.append((layer, name, written, got))
    return report(ns.out, ns.variant, recalled)


if __name__ == "__main__":
    sys.exit(main())
