#!/usr/bin/env python3
"""The organ SUSTPED bits of a program, through a recall and the pedal (OS v1.66).

For each case the SUSTPED bits of layer A and layer B in the organ block of one `.ns4p` are
patched (the bits `crates/nord-core/src/cbin/organ_preset.rs` decodes, read from that source),
the program is put in the Store record and the full machine boots, so the firmware recalls it.
Then it reads `Edt_Org_kSustainEnable` (`0x164`) of both organ layers, presses key 60,
puts the sustain pedal down, lifts the key and lifts the pedal, counting the PNO core 1 words of
each of the last two steps: a held key writes at the pedal up, not at the key up. Exit code 0 when
the parameters equal the patched bits and layer A holds exactly with its bit set.

The program must play organ layer A.

    C=target/fw_unpacked
    uv run --with unicorn --with capstone python tools/arm_organ_sustped.py \\
        $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin "B3 70s Rock.ns4p"

`--eeprom` is the image of `arm_store.py store`. Result: `docs/research/organ-sustped.md`.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arm_vibrato_types as avt

ORGAN_PRESET_RS = Path(__file__).resolve().parents[1] / "crates/nord-core/src/cbin/organ_preset.rs"


def rust_bits(path: Path = ORGAN_PRESET_RS) -> tuple[int, int]:
    """The layer A and layer B SUSTPED bits the Rust organ block decoder reads."""
    text = path.read_text(encoding="utf-8")
    bases = re.findall(r"unpack_organ_layer_block\(&mut r,\s*(\d+)\)", text)
    field = re.search(
        r"fn unpack_organ_layer_block.*?r\.set_bit_pos\(base \+ (\d+)\)\?;\s*"
        r"let octave = decode_signed\(r\.read_bits\((\d+)\)\?, \d+\).*?;\s*"
        r"let sustain_enable = r\.read_bool\(\)\?;",
        text,
        re.S,
    )
    if len(bases) != 2 or not field:
        raise ValueError(f"organ sustain layout not found in {path}")
    at = int(field[1]) + int(field[2])
    return int(bases[0]) + at, int(bases[1]) + at


#: First bit of the layer A and layer B SUSTPED inside the organ block.
BITS = rust_bits()
EDIT_ID = 0x164
CASES = ((0, 0), (1, 0), (0, 1))
#: The rotor words the harness repeats every tick.
IDLE_WORDS = (0xB2F25, 0xB2F26, 0xB2FA1)


def patch(program: bytes, bits: tuple[int, int]) -> bytes:
    """`program` with the layer A and layer B SUSTPED bits set to `bits`."""
    out = bytearray(program)
    for first, value in zip(BITS, bits, strict=True):
        byte, mask = avt.ORGAN_OFFSET + first // 8, 0x80 >> (first % 8)
        out[byte] = (out[byte] & ~mask) | (mask if value else 0)
    return bytes(out)


def verdict(bits: tuple[int, int], held: tuple[int, int], at_key_up: int, at_lift: int) -> bool:
    """The parameters equal the bits, and the key-off words leave at the pedal up iff A holds."""
    holds = at_key_up == 0 and at_lift > 0
    releases = at_key_up > 0
    return held == bits and (holds if bits[0] else releases)


def run(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    import arm_dsp_capture as dc
    import arm_edit_capture as aec
    import arm_keydown as kd
    import arm_program_load as apl
    import arm_screens as sc
    import arm_voice_gate as vg

    failed = False
    for bits in CASES:
        session = sc.Session(ns.image, ns.sram)
        program = patch(ns.program.read_bytes(), bits)
        session.load_eeproms(apl.build_image(ns.eeprom.read_bytes(), program, "Probe"))
        kd.install_board_present(session.emu)
        session.boot()
        rig = kd.Rig(session.emu, kd.Uart2().install(session.emu))
        session.emu.install_dsp_ports()
        dc.install_dsp_ack(session.emu)
        vg.install_spi_neutral(session.emu)
        dc.run_phase(rig, dc.LOAD_TICKS, "load")
        dc.run_phase(rig, dc.IDLE_TICKS, "idle")
        cells: dict[int, int] = {}
        for store in (s for s in aec.find_stores(session.emu) if s.kind == "organ"):
            cell = aec.value_cell(session.emu, store.address, EDIT_ID)
            if cell:
                cells[store.layer] = session.emu.read32(cell)

        def step(message: bytes) -> int:
            rows = dc.run_phase(rig, 240, "k", lambda m=message: rig.send(m))  # noqa: B023
            parsed = [dc.parse_row(r) for r in rows]
            return sum(
                (p["chip"], p["core"]) == ("PNO", 1) and p["dm"] not in IDLE_WORDS for p in parsed
            )

        step(kd.note_on(60, 100))
        step(bytes([0xB0, 64, 127]))
        at_key_up = step(kd.note_off(60))
        at_lift = step(bytes([0xB0, 64, 0]))
        held = (cells.get(0, -1), cells.get(1, -1))
        good = verdict(bits, held, at_key_up, at_lift)
        failed |= not good
        print(
            f"bits {bits}: parameter {held}, words at key up {at_key_up}, at pedal up {at_lift}"
            f" {'ok' if good else 'FAIL'}"
        )
    return int(failed)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("program", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
