#!/usr/bin/env python3
"""Value laws of MIDI controllers, and who reads the pressure and SysEx events (OS v1.66).

* `laws`: for each controller of `LAW_CCS` and every value `0..127`, the value the ARM hands the
  value store setter (`r3` at `0xC00D051C`, also reached through `0xC011AED0`), matched against
  the knob law `min + (v * (max - min + 1)) >> 7` (over `0..16383` that is `v * 128`).
* `consumers`: which words of the queued MIDI event the firmware reads for channel pressure,
  polyphonic key pressure and a system exclusive message.

    uv run --with unicorn python tools/arm_midi_cc_open.py laws target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
        --csv docs/research/data/midi-cc-laws.csv
    uv run --with unicorn python tools/arm_midi_cc_open.py consumers ...

Output is derived numbers and firmware parameter names only (D20 / D128).
Evidence and limits: `docs/research/midi-cc-open-controllers.md`.
"""

from __future__ import annotations

import argparse
import csv
import sys
from pathlib import Path

PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"
# Switches (CC 84, 91, 105), effect numbers, then the controllers of `engine/appendix_cc`.
LAW_CCS = (
    *(84, 91, 105),
    *(86, 89, 90, 93, 94, 95, 102, 103, 104, 107, 110, 113),
    *(12, 35, 36, 40, 41, 44, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57),
    *(68, 69, 71, 73, 74, 76, 77, 79),
)
# VERIFIED (disassembly and run): the note number (or -1 for channel pressure) is word `+0xC` of a
# queued event; words `+8` (channel) and `+0x10` (value) are the other two.
NOTE_OFFSET = 0x0C
# VERIFIED (run): where each producer has its queue slot address, `pc -> register number`.
SLOT_SITES = {0xC00854A4: 0, 0xC0085580: 0, 0xC008DAF8: 2}
# The queue dispatcher reads word 0 (the event class) of every event, handled or not.
DISPATCH_OFFSET = 0x00
MESSAGES = {
    "channel pressure": bytes([0xD0, 100]),
    "poly pressure": bytes([0xA0, 60, 100]),
    "sysex (Clavia id)": bytes([0xF0, 0x33, 0x7F, 1, 2, 3, 0xF7]),
}


def knob(value: int, lo: int, hi: int) -> int:
    """The firmware's knob law."""
    return lo + ((value * (hi - lo + 1)) >> 7)


def held(seen: list[int | None]) -> list[int | None]:
    """The stored value after each step: the setter is only called when the value changes."""
    out: list[int | None] = []
    for value in seen:
        out.append(value if value is not None else (out[-1] if out else None))
    return out


def values_off(seen: list[int | None], lo: int, hi: int) -> int:
    """How many of `seen[v]` differ from the knob law."""
    return sum(got != knob(v, lo, hi) for v, got in enumerate(held(seen)))


def handler_reads(reads: list[int]) -> list[int]:
    """Event words read by something other than the queue dispatcher."""
    return sorted({r for r in reads if r != DISPATCH_OFFSET})


def param_table(path: Path) -> dict[int, tuple[str, int, int]]:
    """`{edit id: (name, minimum, maximum)}` of `arm-edit-params.csv`."""
    with path.open(encoding="utf-8") as fh:
        return {
            int(r["id"], 0): (r["name"], int(r["min"]), int(r["max"])) for r in csv.DictReader(fh)
        }


def signed(word: int) -> int:
    return word - (1 << 32) if word >> 31 else word


def run_laws(rig, out: Path | None) -> int:  # pragma: no cover - needs the local firmware
    import arm_edit_capture as ec

    emu = rig.emu
    regs = emu._u.arm_const
    params = param_table(PARAMS_CSV)
    calls: list[tuple[int, int]] = []

    def on_set(uc, _a, _s, _u) -> None:  # noqa: ANN001
        edit_id = emu.read32(uc.reg_read(regs.UC_ARM_REG_R2))
        calls.append((edit_id, signed(uc.reg_read(regs.UC_ARM_REG_R3))))

    for setter in ec.STORE_SETTERS:
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_set, begin=setter, end=setter)
    rows, bad = [], 0
    for cc in LAW_CCS:
        rig.send(bytes([0xB0, cc, 127]))
        rig.tick(12)
        seen: dict[int, list[int | None]] = {}
        for value in range(128):
            calls.clear()
            rig.send(bytes([0xB0, cc, value]))
            rig.tick(12)
            for edit_id, got in calls:
                seen.setdefault(edit_id, [None] * 128)[value] = got
        if not seen:
            rows.append((cc, "", "", "", 128))
            bad += 1
        for edit_id, values in sorted(seen.items()):
            name, lo, hi = params[edit_id]
            off = values_off(values, lo, hi)
            bad += off > 0
            rows.append((cc, name, lo, hi, off))
    lines = [("cc", "parameter", "min", "max", "values_off"), *rows]
    text = "".join(",".join(map(str, row)) + "\n" for row in lines)
    if out:
        out.write_text(text, encoding="utf-8")
    print(text, end="")
    return 1 if bad else 0


def run_consumers(rig) -> int:  # pragma: no cover - needs the local firmware
    import arm_steady as ast

    emu = rig.emu
    regs = emu._u.arm_const
    slots: list[int] = []
    reads: list[int] = []

    def on_slot(uc, address, _s, _u) -> None:  # noqa: ANN001
        slots.append(uc.reg_read(regs.UC_ARM_REG_R0 + SLOT_SITES[address]))

    def on_read(_uc, _access, address, _size, _value, _user) -> None:  # noqa: ANN001
        reads.extend(address - base for base in slots if base <= address < base + 0x40)

    for site in SLOT_SITES:
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_slot, begin=site, end=site)
    emu.uc.hook_add(emu._u.UC_HOOK_MEM_READ, on_read)
    rig.tick(200)
    settled = ast.snapshot(emu)
    results = {}
    for label, data in MESSAGES.items():
        ast.restore(emu, settled)
        emu.install_dsp_ports()
        slots.clear()
        reads.clear()
        rig.send(data)
        rig.tick(60)
        results[label] = handler_reads(reads)
        print(f"{label}: queued {bool(slots)}, handler reads {[hex(r) for r in results[label]]}")
    poly, chan = results["poly pressure"], results["channel pressure"]
    same = bool(poly) and poly == chan and NOTE_OFFSET not in poly
    return 0 if same and not results["sysex (Clavia id)"] else 1


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("command", choices=["laws", "consumers"])
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--csv", type=Path)
    args = ap.parse_args(argv)

    import arm_keydown as kd

    rig = kd.build_rig(args.image, args.sram, args.cache)
    if args.command == "laws":
        return run_laws(rig, args.csv)
    return run_consumers(rig)


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
