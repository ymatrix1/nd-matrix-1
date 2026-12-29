#!/usr/bin/env python3
"""The words the ARM writes for held Farfisa keys (v1.66).

Boots the full machine with a Farfisa program in the Store record, presses keys one at a time and,
after each, checks that the newest key's weight on PNO core 1 is
`floor(2^23 / (48 + 8 (held - 1))) * 2^-23` and that the bias word is the one key bias times
`held * weight(held) / weight(1)`. Exit code 0 when every weight is exact and every bias is within
`BIAS_TOLERANCE`.

    C=target/fw_unpacked
    uv run --with unicorn --with capstone python tools/arm_farfisa_keys.py \\
        $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \\
        "Tiny Transistor.ns4p" --keys 20 --velocity 100

Result: `docs/research/organ-farfisa-key-count.md`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

#: PNO core 1: the first weight word of key 0, and the first shared bias word.
WEIGHT_BASE = 0x95FE4
BIAS_WORD = 0xC2D58
#: Largest relative distance of a bias word from the law (the ARM's own rounding).
BIAS_TOLERANCE = 5e-5


def as_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def weight(held: int) -> float:
    """The weight of each key with `held` keys down."""
    return ((1 << 23) // (48 + 8 * (held - 1))) / (1 << 23)


def bias(one: float, held: int) -> float:
    """The bias word with `held` keys down, from the word of one key."""
    return one * held * weight(held) / weight(1)


def check(held: int, key_word: int, bias_word: int, one_bias: float) -> tuple[bool, float]:
    """`(the weight is exact, the bias error)` for the words after the `held`th key."""
    error = abs(as_f32(bias_word) / bias(one_bias, held) - 1.0)
    return as_f32(key_word) == weight(held), error


def run(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_dsp_capture as dc
    import arm_keydown as kd
    import arm_program_load as apl
    import arm_screens as sc
    import arm_voice_gate as vg

    session = sc.Session(ns.image, ns.sram)
    session.load_eeproms(
        apl.build_image(ns.eeprom.read_bytes(), ns.program.read_bytes(), ns.program.stem[:23])
    )
    kd.install_board_present(session.emu)
    session.boot()
    rig = kd.Rig(session.emu, kd.Uart2().install(session.emu))
    session.emu.install_dsp_ports()
    dc.install_dsp_ack(session.emu)
    vg.install_spi_neutral(session.emu)
    dc.run_phase(rig, dc.LOAD_TICKS, "load")
    dc.run_phase(rig, dc.IDLE_TICKS, "idle")
    words: dict[int, int] = {}
    one_bias = 0.0
    failed = False
    for held in range(1, ns.keys + 1):
        key = 36 + 3 * (held - 1)
        note = kd.note_on(key, ns.velocity)
        for row in dc.run_phase(rig, 150, "on", lambda n=note: rig.send(n)):
            parsed = dc.parse_row(row)
            if (parsed["chip"], parsed["core"]) == ("PNO", 1):
                words[parsed["dm"]] = parsed["w2"]
        if held == 1:
            one_bias = as_f32(words[BIAS_WORD])
        exact, error = check(held, words[WEIGHT_BASE + key], words[BIAS_WORD], one_bias)
        failed |= not exact or error > BIAS_TOLERANCE
        print(f"{held} held: weight {'exact' if exact else 'DIFFERS'}, bias error {error:.1e}")
    return int(failed)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("program", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--keys", type=int, default=20)
    ap.add_argument("--velocity", type=int, default=100)
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
