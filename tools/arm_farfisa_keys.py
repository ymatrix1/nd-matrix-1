#!/usr/bin/env python3
"""The words the ARM writes for held Farfisa keys (v1.66).

Boots the full machine with a Farfisa program in the Store record, presses keys one at a time and
then releases them one at a time. After every event it checks, on PNO core 1, that each sum of
each held key holds `floor(2^23 / (48 + 8 (held - 1))) * 2^-23`, that each sum of a released key
holds 0, and that the bias word is the one key bias times `held * weight(held) / weight(1)`.
Exit code 0 when every weight is exact and every bias is within `BIAS_TOLERANCE`.

`--start`, `--step` and `--keys` pick the keys. `--two-layers` copies organ layer A of the program
into layer B, enables both and checks each layer's own words against the count of one layer.

    C=target/fw_unpacked
    uv run --with unicorn --with capstone python tools/arm_farfisa_keys.py \\
        $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \\
        "Tiny Transistor.ns4p" --velocity 100

Result: `docs/research/organ-farfisa-key-count.md`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arm_vibrato_types as avt

#: PNO core 1: the first weight word of key 0, and the first shared bias word.
WEIGHT_BASE = 0x95FE4
BIAS_WORD = 0xC2D58
#: Layer B: the same words, this far behind those of layer A.
LAYER_B_WEIGHT, LAYER_B_BIAS = 0x2F0, 0x44
#: Organ block bits of the two layer enables, and of the layer A and layer B records.
ENABLE_BITS, LAYER_A, LAYER_B = (9, 10), 144, 392
LAYER_BITS = 248
#: A key's sums: offset from its first weight word, and the last key that has the sum.
SUMS = ((0, 108), (0x62, 108), (0xD0, 96), (0x135, 89))
#: Largest relative distance of a bias word from the law (the ARM's own rounding).
BIAS_TOLERANCE = 1.5e-4


def as_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def weight(held: int) -> float:
    """The weight of each key with `held` keys down."""
    return ((1 << 23) // (48 + 8 * (held - 1))) / (1 << 23)


def bias(one: float, held: int) -> float:
    """The bias word with `held` keys down, from the word of one key."""
    return one * held * weight(held) / weight(1)


def two_layers(program: bytes) -> bytes:
    """`program` with organ layer A copied into layer B and both layers enabled."""

    def at(bit: int) -> tuple[int, int]:
        return avt.ORGAN_OFFSET + bit // 8, 0x80 >> (bit % 8)

    out = bytearray(program)
    bits = []
    for i in range(LAYER_BITS):
        byte, mask = at(LAYER_A + i)
        bits.append(bool(program[byte] & mask))
    for bit, value in [(LAYER_B + i, v) for i, v in enumerate(bits)] + [
        (b, True) for b in ENABLE_BITS
    ]:
        byte, mask = at(bit)
        out[byte] = (out[byte] & ~mask) | (mask if value else 0)
    return bytes(out)


def check(
    held: list[int],
    released: list[int],
    words: dict[int, int],
    one_bias: float,
    layer: int = 0,
):
    """`(wrong weight words, bias error)` of the DM `words` with the keys `held` down."""
    wrong = 0
    for key in held + released:
        want = weight(len(held)) if key in held else 0.0
        for offset, last in SUMS:
            address = WEIGHT_BASE + layer * LAYER_B_WEIGHT + key + offset
            if key <= last and as_f32(words.get(address, 0)) != want:
                wrong += 1
    got = as_f32(words.get(BIAS_WORD + layer * LAYER_B_BIAS, 0))
    error = abs(got / bias(one_bias, len(held)) - 1.0) if held else abs(got)
    return wrong, error


def run(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    import arm_dsp_capture as dc
    import arm_keydown as kd
    import arm_program_load as apl
    import arm_screens as sc
    import arm_voice_gate as vg

    session = sc.Session(ns.image, ns.sram)
    program = ns.program.read_bytes()
    layers = 1
    if ns.two_layers:
        program, layers = two_layers(program), 2
    session.load_eeproms(apl.build_image(ns.eeprom.read_bytes(), program, ns.program.stem[:23]))
    kd.install_board_present(session.emu)
    session.boot()
    rig = kd.Rig(session.emu, kd.Uart2().install(session.emu))
    session.emu.install_dsp_ports()
    dc.install_dsp_ack(session.emu)
    vg.install_spi_neutral(session.emu)
    dc.run_phase(rig, dc.LOAD_TICKS, "load")
    dc.run_phase(rig, dc.IDLE_TICKS, "idle")
    keys = [ns.start + ns.step * i for i in range(ns.keys)]
    events = [(k, kd.note_on(k, ns.velocity)) for k in keys]
    events += [(k, kd.note_off(k)) for k in keys]
    words: dict[int, int] = {}
    held: list[int] = []
    released: list[int] = []
    one_bias = 0.0
    failed = False
    for key, message in events:
        down = key not in held
        if down:
            held.append(key)
        else:
            held.remove(key)
            released.append(key)
        for row in dc.run_phase(rig, 150, "key", lambda m=message: rig.send(m)):
            parsed = dc.parse_row(row)
            if (parsed["chip"], parsed["core"]) == ("PNO", 1):
                words[parsed["dm"]] = parsed["w2"]
        if not one_bias:
            one_bias = as_f32(words[BIAS_WORD])
        results = [check(held, released, words, one_bias, layer) for layer in range(layers)]
        wrong = sum(w for w, _ in results)
        error = max(e for _, e in results)
        failed |= wrong > 0 or error > BIAS_TOLERANCE
        event = "down" if down else "up"
        print(f"{event} {key}: {len(held)} held, {wrong} wrong words, bias error {error:.1e}")
    return int(failed)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("program", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--keys", type=int, default=18)
    ap.add_argument("--start", type=int, default=36)
    ap.add_argument("--step", type=int, default=3)
    ap.add_argument("--two-layers", action="store_true")
    ap.add_argument("--velocity", type=int, default=100)
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
