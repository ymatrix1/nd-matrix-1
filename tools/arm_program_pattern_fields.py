#!/usr/bin/env python3
"""Does the firmware read each Synth pattern field of a `.ns4p` where the decoder reads it?

Writes a chosen value into every field of `crates/nord-core/src/cbin/synth_pattern.rs` on all three
synth layers of a factory program, puts it in the EEPROM Store record, boots the full machine so
the firmware recalls it, and reads the recalled edit value of each field. A field whose recalled
value follows the written one over the layers and variants has its offset, width and encoding
confirmed by the firmware.

    python tools/arm_program_pattern_fields.py <CODE> <SRAM> --eeprom target/oled/eeprom.bin \
        --program "A.ns4p" --variant 0 --out pattern0.csv

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import re
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_synth_fields as sf
from arm_arp_flag_trace import set_bits

# Field name -> edit parameter name in `docs/research/arm-edit-params.csv`.
BY_NAME: dict[str, str] = {
    "enabled": "Edt_Syn_kArpPtnEnable",
    "steps": "Edt_Syn_kArpPtnLen",
    "accent": "Edt_Syn_kArpPtnAcc",
    "gate": "Edt_Syn_kArpPtnDur",
    "pan": "Edt_Syn_kArpPtnPan",
}

PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"
RUST_SRC = Path(__file__).resolve().parents[1] / "crates/nord-core/src/cbin/synth_pattern.rs"


def load_fields_from_rust(path: Path = RUST_SRC) -> tuple[sf.Field, ...]:
    """Parse `ENABLED_BIT`, `LENGTH_BIT`, and 32-bit word read order from `synth_pattern.rs`."""
    src = path.read_text(encoding="utf-8")
    enabled_match = re.search(r"const\s+ENABLED_BIT:\s*usize\s*=\s*(\d+)\s*;", src)
    length_match = re.search(r"const\s+LENGTH_BIT:\s*usize\s*=\s*(\d+)\s*;", src)
    if not enabled_match or not length_match:
        raise ValueError(f"could not find ENABLED_BIT/LENGTH_BIT in {path}")
    enabled_bit = int(enabled_match.group(1))
    length_bit = int(length_match.group(1))

    read_fn_match = re.search(r"fn\s+read\b.*?\{(.*?)\n    \}", src, re.DOTALL)
    if not read_fn_match:
        raise ValueError(f"could not find SynthPatternDecoded::read in {path}")
    words = re.findall(
        r"let\s+(accent|gate|pan)\s*=\s*r\.read_bits\(32\)\?",
        read_fn_match.group(1),
    )
    if len(words) != 3 or set(words) != {"accent", "gate", "pan"}:
        raise ValueError(f"expected accent/gate/pan read_bits(32) order in {path}, got {words}")

    fields: list[sf.Field] = [
        sf.Field("enabled", "layer", enabled_bit, 1),
        sf.Field("steps", "layer", length_bit, 4),
    ]
    offset = length_bit + 4
    for name in words:
        fields.append(sf.Field(name, "layer", offset, 32))
        offset += 32
    return tuple(fields)


# Layer-relative bit offsets and widths parsed from `crates/nord-core/src/cbin/synth_pattern.rs`.
ALL_FIELDS: tuple[sf.Field, ...] = load_fields_from_rust()
BY_FIELD: dict[str, sf.Field] = {f.name: f for f in ALL_FIELDS}

# Valid 2-bit step alphabet sizes for each 32-bit pattern word (16 steps x 2 bits).
WORD_STEP_MAX: dict[str, int] = {
    "accent": 1,  # 0 = normal, 1 = accent (EMPIRICAL)
    "gate": 3,  # 0 = E, 1 = q, 2 = Q, 3 = rest
    "pan": 2,  # 0 = C, 1 = L, 2 = R
}


def edit_table(path: Path = PARAMS_CSV) -> dict[str, tuple[int, int, int]]:
    """Resolves `BY_NAME` in `docs/research/arm-edit-params.csv` to `(edit_id, min, max)`."""
    rows: dict[str, tuple[int, int, int]] = {}
    with path.open(newline="") as f:
        for row in csv.reader(f):
            if len(row) > 5 and row[3].startswith("Edt_Syn_"):
                rows[row[3]] = (int(row[1], 0), int(row[4]), int(row[5]))
    return {field: rows[name] for field, name in BY_NAME.items()}


def _to_i32(value: int) -> int:
    u32 = value & 0xFFFFFFFF
    return u32 - (1 << 32) if u32 >> 31 else u32


def chosen_value(field_name: str, low: int, high: int, variant: int, layer: int) -> int:
    """Deterministic value per `(field, layer, variant)`.

    For 32-bit pattern words, packs 16 valid 2-bit steps so the firmware does not clamp them.
    """
    if field_name == "enabled":
        return (layer + variant) % 2
    if field_name in WORD_STEP_MAX:
        step_max = WORD_STEP_MAX[field_name]
        word = 0
        for step in range(16):
            digest = hashlib.sha256(f"{field_name}/{layer}/{variant}/{step}".encode()).digest()
            code = digest[0] % (step_max + 1)
            word |= code << (2 * step)
        return word
    digest = hashlib.sha256(f"{field_name}/{layer}/{variant}".encode()).digest()
    return low + int.from_bytes(digest[:4], "big") % (high - low + 1)


def expected(field: str, written: int) -> int:
    """Expected signed 32-bit recalled edit value for a written file value.

    `steps` is stored as `steps - 2` (`0..=14`), while `Edt_Syn_kArpPtnLen` holds
    `steps - 1` (`1..=15`). The 32-bit words are stored verbatim and held as signed i32.
    """
    if field == "steps":
        return written + 1
    if field in WORD_STEP_MAX:
        return _to_i32(written)
    return written


def plan(table: dict[str, tuple[int, int, int]], variant: int) -> dict[tuple[int, str], int]:
    """`(layer, field)` -> raw unsigned value written into the `.ns4p` bitstream."""
    out: dict[tuple[int, str], int] = {}
    for field in ALL_FIELDS:
        _, low, high = table[field.name]
        if field.name == "steps":
            # File holds `Edt_Syn_kArpPtnLen - 1` (0..=14).
            low -= 1
            high -= 1
        for layer in range(3):
            out[layer, field.name] = chosen_value(field.name, low, high, variant, layer)
    return out


def patch(program: bytes, values: dict[tuple[int, str], int]) -> bytes:
    """Returns `program` with every planned pattern field written."""
    for (layer, name), value in values.items():
        field = BY_FIELD[name]
        base = sf.LAYER_BASES[layer]
        bit = sf.NS4P_SYNTH_OFFSET * 8 + base + field.offset
        program = set_bits(program, bit, field.width, value & ((1 << field.width) - 1))
    return program


def report(out: Path, variant: int, recalled: list[tuple[int, str, int, list[int]]]) -> int:
    """Writes every `(variant, layer, field, written, recalled, match)` row to `out`.

    Returns 1 when any row does not match (missing cell or disagreeing stores count as mismatch).
    """
    wrong = 0
    out.parent.mkdir(parents=True, exist_ok=True)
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
    session.load_eeproms(pg.build_image(ns.eeprom.read_bytes(), program, "Pattern"))
    session.boot()
    session.run(ns.ticks)
    emu = session.emu
    stores = [s for s in aec.find_stores(emu) if s.kind == "synth"]
    clients = sorted({s.layer for s in stores})
    if len(clients) < 3:
        print(f"expected 3 synth store layers, found {len(clients)}", file=sys.stderr)
        return 1
    recalled: list[tuple[int, str, int, list[int]]] = []
    for (layer, name), written in sorted(values.items()):
        got: list[int] = []
        for store in (s for s in stores if s.layer == clients[layer]):
            cell = aec.value_cell(emu, store.address, table[name][0])
            if cell:
                raw = emu.read32(cell)
                got.append(_to_i32(raw))
        recalled.append((layer, name, written, got))
    rc = report(ns.out, ns.variant, recalled)
    total = len(recalled)
    matched = sum(
        1
        for _, name, written, got in recalled
        if "/".join(str(v) for v in sorted(set(got))) == str(expected(name, written))
    )
    print(f"variant {ns.variant}: {matched}/{total} matched -> {ns.out}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
