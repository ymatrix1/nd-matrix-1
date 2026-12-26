#!/usr/bin/env python3
"""Does the Clav variation (`Edt_Pno_kVariation`) change what the firmware sends to play a note?

A factory Clavinet program is put into the Store record of the EEPROM image
(`arm_program_load.build_image`) once per variation value, so only the two variation bits differ.
The firmware boots with each image and recalls the program itself, the Clavinet `.npno` is served
through `arm_piano_load.LibraryStub`, and notes are played over MIDI (`arm_keydown`). Compared
between the variants: every edit dispatch of the recall (`0xC00CC4F0`) and the DSP / SMP messages of
the recall, of loading and selecting the sound, and of each note-on and note-off. `--compare` exits
1 when a stream is empty on both sides.

    python tools/arm_clav_variation.py <CODE> <SRAM> --eeprom target/oled/eeprom.bin \
        --ns4b "<backup>.ns4b" --program "Program/Bank A/Classic Wah Clav.ns4p" \
        --variant 0 --out target/clav/v0.json
    python tools/arm_clav_variation.py <CODE> <SRAM> --eeprom target/oled/eeprom.bin \
        --ns4b "<backup>.ns4b" --program "Program/Bank A/Classic Wah Clav.ns4p" \
        --variant 2 --out target/clav/v2.json
    python tools/arm_clav_variation.py --compare target/clav/v0.json target/clav/v2.json

Reads the local firmware only; the output is derived data (keep it under `target/`).
"""

from __future__ import annotations

import argparse
import json
import sys
import zipfile
from pathlib import Path

CBIN_HEADER = 48
# VERIFIED (`cbin/presets.rs`): the piano block is payload bytes 180..327.
PIANO_OFFSET = 180
# VERIFIED (`cbin/piano_preset.rs`, piano-touch-curves s4): layer blocks at bit 104 (A) and 200
# (B), variation is the two bits at `+26..+28` (MSB first).
LAYER_BITS = {"a": 104, "b": 200}
VARIATION_REL = 26
EDIT_VARIATION = 0x155
EDIT_DISPATCH = 0xC00CC4F0


def variation_bit(layer: str) -> int:
    """File bit position (MSB first) of the variation field of `layer` in a `.ns4p`."""
    return (CBIN_HEADER + PIANO_OFFSET) * 8 + LAYER_BITS[layer] + VARIATION_REL


def get_variation(program: bytes, layer: str) -> int:
    """Variation value 0..3 of `layer`."""
    first = variation_bit(layer)
    bits = [(program[p // 8] >> (7 - p % 8)) & 1 for p in (first, first + 1)]
    return bits[0] << 1 | bits[1]


def set_variation(program: bytes, layer: str, value: int) -> bytes:
    """`program` with the variation of `layer` set to `value`; no other bit changes."""
    if not 0 <= value <= 3:
        raise ValueError(f"variation {value} out of 0..3")
    out = bytearray(program)
    first = variation_bit(layer)
    for i, p in enumerate((first, first + 1)):
        mask = 0x80 >> (p % 8)
        out[p // 8] = out[p // 8] & ~mask | (mask if value >> (1 - i) & 1 else 0)
    return bytes(out)


def first_difference(a: list, b: list) -> tuple[int, object, object] | None:
    """Index and items of the first difference of two sequences (`None`: identical)."""
    for i, (x, y) in enumerate(zip(a, b, strict=False)):
        if x != y:
            return i, x, y
    if len(a) != len(b):
        i = min(len(a), len(b))
        return i, a[i] if i < len(a) else None, b[i] if i < len(b) else None
    return None


def empty_streams(a: dict, b: dict) -> list[str]:
    """Streams with no item on either side: they compare nothing."""
    keys = set(a["streams"]) | set(b["streams"])
    return sorted(k for k in keys if not a["streams"].get(k) and not b["streams"].get(k))


def compare(a: dict, b: dict) -> list[str]:
    """One line per captured stream: its length and first difference."""
    lines = []
    for key in sorted(set(a["streams"]) | set(b["streams"])):
        x, y = a["streams"].get(key, []), b["streams"].get(key, [])
        diff = first_difference(x, y)
        state = "identical" if diff is None else f"DIFFERS at {diff[0]}: {diff[1]} != {diff[2]}"
        if not x and not y:
            state = "EMPTY, nothing compared"
        lines.append(f"{key}: {len(x)} / {len(y)} items, {state}")
    return lines


def capture(ns: argparse.Namespace) -> dict:  # pragma: no cover - needs the local firmware
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_edit_capture as aec
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_program_load as pg
    import arm_screens as sc
    import arm_steady as ast
    import unicorn.arm_const as uc_arm

    with zipfile.ZipFile(ns.ns4b) as archive:
        program = archive.read(ns.program)
    stored = get_variation(program, ns.layer)
    program = set_variation(program, ns.layer, ns.variant)
    session = sc.Session(ns.image, ns.sram)
    emu = session.emu
    kd.install_board_present(emu)
    edits: list[tuple[int, int, int]] = []

    def on_edit(uc, *_) -> None:  # noqa: ANN001
        store, ident = uc.reg_read(uc_arm.UC_ARM_REG_R0), uc.reg_read(uc_arm.UC_ARM_REG_R2)
        value = emu.read32(uc.reg_read(uc_arm.UC_ARM_REG_R3))
        if not edits:  # the static initialiser cleared the fake ports: build them again
            emu.install_dsp_ports()
        edits.append((store, ident, value))

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_edit, begin=EDIT_DISPATCH, end=EDIT_DISPATCH)
    cores: list[int] = []
    emu.uc.hook_add(
        emu._u.UC_HOOK_CODE,
        lambda uc, *_: cores.append(uc.reg_read(uc_arm.UC_ARM_REG_R2)),
        begin=0xC011AA38,  # Touch handler store: r2 = piano core of the layer (D117)
        end=0xC011AA38,
    )
    session.load_eeproms(pg.build_image(ns.eeprom.read_bytes(), program, "Clav"))
    session.boot()
    session.run(ns.ticks)
    recall = [f"{m.chip},{m.path},{m.core},{m.dm_word:#x},{m.word2:#010x}" for m in emu.messages]
    emu.clear_messages()
    emu.install_dsp_ports()
    rig = kd.Rig(emu, kd.Uart2().install(emu))
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    core = cores[0 if ns.layer == "a" else 1]
    pl.select_sound(emu, 1, core=core)
    pl.install_dsp_ready(emu)
    # What loading and selecting the sound sent, then the two ticks after (`Rig.tick` clears the
    # port record first, so read it before).
    sent = list(emu.messages)
    sent += [m for _, m in rig.tick(2)]
    setup = [f"{m.chip},{m.path},{m.core},{m.dm_word:#x},{m.word2:#010x}" for m in sent]
    streams: dict[str, list] = {
        "recall edits": [list(e) for e in edits],
        "recall messages": recall,
        "sound setup messages": setup,
    }
    # What the firmware holds after the recall, per piano layer client (D142 method).
    stored_cells = {}
    for store in (s for s in aec.find_stores(emu) if s.kind == "piano"):
        cell = aec.value_cell(emu, store.address, EDIT_VARIATION)
        stored_cells[f"{store.layer}@{store.address:#x}"] = emu.read32(cell) if cell else -1
    blob = ast.snapshot(emu)
    for note in ns.notes:
        for velocity in ns.velocities:
            ast.restore(emu, blob)
            emu.install_dsp_ports()
            ast.enable_real_timer(emu)
            rows = kd.capture_note(rig, note, velocity, {}, on_ticks=40, off_ticks=40)
            streams[f"note {note} velocity {velocity}"] = rows
    return {
        "program": ns.program,
        "layer": ns.layer,
        "stored": stored,
        "variant": ns.variant,
        "bound": pl.bound_sound(emu, core),
        "cells": stored_cells,
        "streams": streams,
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path, nargs="?")
    ap.add_argument("sram", type=Path, nargs="?")
    ap.add_argument("--compare", type=Path, nargs=2)
    ap.add_argument("--eeprom", type=Path, default=Path("target/oled/eeprom.bin"))
    ap.add_argument("--ns4b", type=Path)
    ap.add_argument("--program", help="archive member of the .ns4p")
    ap.add_argument("--npno", default="Piano/Clavinet/Clavinet D6  6.1.npno")
    ap.add_argument("--layer", choices=sorted(LAYER_BITS), default="a")
    ap.add_argument("--variant", type=int, choices=range(4))
    ap.add_argument("--notes", type=int, nargs="+", default=[36, 60, 84])
    ap.add_argument("--velocities", type=int, nargs="+", default=[40, 100])
    ap.add_argument("--ticks", type=int, default=300)
    ap.add_argument("--out", type=Path)
    ns = ap.parse_args(argv)
    if ns.compare:
        a, b = (json.loads(p.read_text("utf-8")) for p in ns.compare)
        print(f"variant {a['variant']} vs {b['variant']} ({a['program']})")
        print("\n".join(compare(a, b)))
        return 1 if empty_streams(a, b) else 0
    result = capture(ns)
    ns.out.parent.mkdir(parents=True, exist_ok=True)
    ns.out.write_text(json.dumps(result), "utf-8")
    print(f"stored {result['stored']}, set {result['variant']}, bound {result['bound']:#x}")
    print(f"variation value cells after the recall: {result['cells']}")
    print({k: len(v) for k, v in result["streams"].items()})
    return 0


if __name__ == "__main__":
    sys.exit(main())
