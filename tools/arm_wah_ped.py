#!/usr/bin/env python3
"""What moves the position of the Mod 1 Wah PED (`kFx1Type` 9), on the booted ARM (OS v1.66).

The ARM sends each WAH stage a rate word (`12800 + 16384 v`) and a position float (`v / 128`).
`v` is the last writer: CC 11 (the control pedal) or the Rate knob, which a type select and a rate
edit send again. CC 4 writes neither word. A program load is not run here. Only the words are
printed and checked (no firmware bytes).

    uv run --with unicorn python -I tools/arm_wah_ped.py CODE SRAM --cache target/settled.snap

See `docs/research/fx-wah-pump-pedal.md`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

# (rate word, position word) of the WAH record per FX unit: 0 organ side, 3 piano.
WORDS = {0: (0xC17EC, 0xC17FC), 3: (0xE1164, 0xE1174)}
# (step, argument, value of `v` the stage must hold afterwards; None: no write; -1: not checked,
# another type uses the same words).
STEPS = (
    ("type", 9, 30),
    ("rate", 40, 40),
    ("cc4", 100, None),
    ("cc11", 100, 100),
    ("rate", 50, 50),
    ("cc11", 10, 10),
    ("type", 0, -1),
    ("type", 9, 50),
)


def expected_words(v: int) -> tuple[int, int]:
    """The rate word and the position float bits for a knob or pedal value `v`."""
    return 12800 + 16384 * v, struct.unpack("<I", struct.pack("<f", v / 128))[0]


def step_ok(seen: dict[int, int], unit: int, value: int | None) -> bool:
    """Whether the writes of one step (`dm_word: word`) leave the unit's WAH at `value`."""
    rate, pos = WORDS[unit]
    got = seen.get(rate), seen.get(pos)
    return got == (None, None) if value is None else got == expected_words(value)


def run(ns) -> int:  # pragma: no cover - needs the booted firmware
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_steady as ast
    import fx_clients as fx

    rig = kd.build_rig(ns.code, ns.sram, ns.cache)
    rig.tick(3)
    base = ast.snapshot(rig.emu)
    params = {p.name: p for p in ec.load_params(ns.params, "kFx1")}
    units = {u.index: u for u in fx.find_units(rig.emu)}
    failed = 0
    for index in WORDS:
        ast.restore(rig.emu, base)
        rig.emu.install_dsp_ports()

        def edit(name: str, value: int, unit=units[index]) -> list:
            p = params[name]
            direct, later, err = ec.apply_value(
                rig.emu, unit.address, p.edit_id, fx.cell_word(p, value)
            )
            if err:
                raise RuntimeError(err)
            return [*direct, *later]

        edit("Edt_Effects_kFx1Enable", 1)
        edit("Edt_Effects_kFx1RateClkDiv", 30)
        for kind, argument, value in STEPS:
            if kind == "type":
                messages = edit("Edt_Effects_kFx1Type", argument)
            elif kind == "rate":
                messages = edit("Edt_Effects_kFx1RateClkDiv", argument)
            else:
                rig.send(bytes([0xB0, 4 if kind == "cc4" else 11, argument]))
                messages = [m for _, m in rig.tick(40)]
            if value == -1:
                continue
            seen = {m.dm_word: m.word2 for m in messages}
            ok = step_ok(seen, index, value)
            failed += not ok
            want = "no write" if value is None else f"v = {value}"
            print(f"unit {index} {kind} {argument}: {want}: {'ok' if ok else 'FAIL'}")
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--params", type=Path, default=Path("docs/research/arm-edit-params.csv"))
    return run(ap.parse_args(argv))


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
