#!/usr/bin/env python3
"""What the pump pedal (CC 87) does to a PED Pump (`kFx1Type` 11), on the booted ARM (OS v1.66).

The type is set through the edit buffer, as the panel sets it. A press (a value of 64 or more
after one below 64) increments the routine's restart counter `c[-0x15]` of the FX unit; a release
and a held pedal write nothing; an LFO Pump (type 10) gets no write. Only the words are printed
and checked (no firmware bytes).

    uv run --with unicorn python -I tools/arm_pump_ped.py CODE SRAM --cache target/settled.snap

See `docs/research/fx-wah-pump-pedal.md`.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

# `c[-0x15]` of the PUMP record per FX unit: 0 organ side, 3 piano.
COUNTER = {0: 0xC1667, 3: 0xE10CF}
# CC 87 values in order, and whether each one is a press.
STEPS = (
    (63, False),
    (64, True),
    (127, False),
    (63, False),
    (100, True),
    (0, False),
    (1, False),
    (127, True),
)


def expected_counters(steps: tuple[tuple[int, bool], ...]) -> list[int | None]:
    """The counter written at each step (`None`: no write), counting presses from 1."""
    count = 0
    out: list[int | None] = []
    for _, press in steps:
        count += press
        out.append(count if press else None)
    return out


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
    for index, address in COUNTER.items():
        for ty in (11, 10):
            ast.restore(rig.emu, base)
            rig.emu.install_dsp_ports()
            for name, value in (
                ("Edt_Effects_kFx1Enable", 1),
                ("Edt_Effects_kFx1RateClkDiv", 30),
                ("Edt_Effects_kFx1Type", ty),
            ):
                p = params[name]
                *_, err = ec.apply_value(
                    rig.emu, units[index].address, p.edit_id, fx.cell_word(p, value)
                )
                if err:
                    raise RuntimeError(err)
            rig.tick(40)
            want = expected_counters(STEPS) if ty == 11 else [None] * len(STEPS)
            for (value, _), expected in zip(STEPS, want, strict=True):
                rig.send(bytes([0xB0, 87, value]))
                seen = {m.dm_word: m.word2 for _, m in rig.tick(40)}
                ok = seen.get(address) == expected
                failed += not ok
                print(
                    f"unit {index} type {ty} cc87 {value}: counter {expected}: "
                    f"{'ok' if ok else 'FAIL'}"
                )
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
