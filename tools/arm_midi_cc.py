#!/usr/bin/env python3
"""Which edit parameters the firmware writes for each incoming MIDI CC and NRPN (OS v1.66).

Boots the ARM (or restores `--cache`), sends the controller bytes on UART2 (channel 1, the
default Global channel) and compares every edit value cell of every layer before and after. Each
controller starts from the settled state (restored after any controller that changed a cell or
sent a DSP message). The
NRPN probe sends CC99, CC98, CC6 = 0 and CC38 = value, and checks each observed value against
`scaled`. Findings: `docs/research/midi-cc-firmware.md`.

    uv run --with unicorn python tools/arm_midi_cc.py target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
        --csv docs/research/data/midi-cc-firmware.csv

Only derived numbers and parameter names are written (no firmware bytes). A parameter is missed
when no probe value differs from what it already holds. Only the focused layers are followed.
"""

from __future__ import annotations

import argparse
import csv
import sys
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path

PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"
CC_VALUES = (100, 20)
NRPN_VALUES = (127, 0, 64, 22, 32)
NRPN_MSBS = range(6)
# Bank select, data entry, (N)RPN selectors and channel mode messages are not controllers.
SKIPPED_CCS = frozenset({0, 6, 32, 38, 98, 99, 100, 101, *range(120, 128)})


@dataclass(frozen=True)
class Hit:
    """One value cell a controller changed."""

    edit_id: int
    name: str
    value: int


def scaled(value: int, lo: int, hi: int) -> int:
    """The parameter value the firmware derives from a 7-bit NRPN `value` for a range `lo..=hi`
    of at most 128 steps: `lo + floor(value * (hi - lo + 1) / 128)`."""
    return lo + value * (hi - lo + 1) // 128


# Data entry rules, checked on waveform NRPN 3:3 (raw value): `(bytes, value written or None)`.
RULES: tuple[tuple[str, tuple[tuple[int, int], ...], int | None], ...] = (
    ("data MSB alone", ((99, 3), (98, 3), (6, 0)), None),
    ("then the LSB", ((38, 9),), 9),
    ("selection is used up", ((38, 11), (6, 0), (38, 13)), None),
    ("LSB alone", ((99, 3), (98, 3), (38, 15)), None),
    ("then the MSB", ((6, 0),), 15),
)


# Voice mode NRPN 3:16 values and the legato word `DM(0xE0024)` the DSP gets for each
# (`synth-voice-mode.md`): Poly and Mono 0, Legato 1, so the order is Poly, Mono, Legato.
LEGATO_DM = 0xE0024
LEGATO_WORDS = ((64, 0), (127, 1), (0, 0))


def signed(word: int) -> int:
    """A 32-bit cell word as a signed number."""
    return word - (1 << 32) if word & 0x80000000 else word


def nrpn_bytes(msb: int, lsb: int, value: int) -> bytes:
    """Channel 1 bytes of NRPN `msb:lsb` with a 7-bit `value` in the data LSB."""
    return bytes([0xB0, 99, msb, 0xB0, 98, lsb, 0xB0, 6, 0, 0xB0, 38, value])


def merge(rows: dict[tuple[str, int], str], key: str, number: int, hits: Iterable[Hit]) -> None:
    """Adds the parameters of `hits` to the row of controller `key number`."""
    for h in hits:
        label = f"0x{h.edit_id:x} {h.name}"
        old = rows.get((key, number), "")
        if label not in old.split("; "):
            rows[(key, number)] = f"{old}; {label}" if old else label


def write_csv(path: Path, rows: dict[tuple[str, int], str]) -> None:
    """`kind,number,parameters`, NRPN numbers as `msb:lsb`."""
    with path.open("w", encoding="utf-8", newline="") as fh:
        out = csv.writer(fh, lineterminator="\n")
        out.writerow(["kind", "number", "parameters"])
        for (kind, number), names in sorted(rows.items()):
            shown = f"{number >> 7}:{number & 127}" if kind == "nrpn" else str(number)
            out.writerow([kind, shown, names])


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - booted firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path, help="settled snapshot, created when missing")
    ap.add_argument("--csv", type=Path, required=True)
    args = ap.parse_args(argv)

    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_steady as ast

    rig = kd.build_rig(args.code, args.sram, args.cache)
    params = ec.load_params(PARAMS_CSV, ".")
    ranges = {p.edit_id: (p.minimum, p.maximum) for p in params}
    cells: dict[int, tuple[int, str]] = {}
    for store in ec.first_store_per_layer(ec.find_stores(rig.emu)):
        for p in params:
            cell = ec.value_cell(rig.emu, store.address, p.edit_id)
            if cell is not None:
                cells.setdefault(cell, (p.edit_id, p.name))

    settled = ast.snapshot(rig.emu)

    dirty = False

    def reset() -> None:
        """Back to the settled state, so one controller (focus, enables) cannot hide another."""
        nonlocal dirty
        if dirty:
            ast.restore(rig.emu, settled)
            rig.emu.install_dsp_ports()
            dirty = False

    def send(data: bytes) -> list[Hit]:
        nonlocal dirty
        before = {c: rig.emu.read32(c) for c in cells}
        rig.send(data)
        dirty = bool(rig.tick(4)) or dirty
        after = {c: rig.emu.read32(c) for c in cells}
        dirty = dirty or after != before
        return [Hit(*cells[c], signed(after[c])) for c in cells if after[c] != before[c]]

    rows: dict[tuple[str, int], str] = {}
    for cc in range(1, 120):
        if cc in SKIPPED_CCS:
            continue
        reset()
        for value in CC_VALUES:
            merge(rows, "cc", cc, send(bytes([0xB0, cc, value])))
    checked = mismatched = 0
    for msb in NRPN_MSBS:
        for lsb in range(128):
            reset()
            for value in NRPN_VALUES:
                hits = send(nrpn_bytes(msb, lsb, value))
                merge(rows, "nrpn", msb << 7 | lsb, hits)
                for h in hits:
                    lo, hi = ranges[h.edit_id]
                    # status words follow their parameter; wide ranges take the raw value
                    if h.name.endswith("Status") or not 0 < hi - lo < 128:
                        continue
                    checked += 1
                    if h.value != scaled(value, lo, hi):
                        mismatched += 1
                        print(f"nrpn {msb}:{lsb}={value} {h.name}: {h.value}")
    reset()
    broken = 0
    for label, messages, expected in RULES:
        hits = send(b"".join(bytes([0xB0, c, v]) for c, v in messages))
        got = next((h.value for h in hits if h.name == "Edt_Syn_kOscWave"), None)
        if got != expected:
            broken += 1
        print(f"rule {label}: {got} (expected {expected})")
    reset()
    for value, expected in LEGATO_WORDS:
        rig.send(nrpn_bytes(3, 16, value))
        words = [m.word2 for _, m in rig.tick(8) if m.dm_word == LEGATO_DM]
        got = words[-1] if words else None
        broken += got != expected
        print(f"voice mode {value}: legato word {got} (expected {expected})")
    write_csv(args.csv, rows)
    print(f"{len(rows)} controllers, scaling checked {checked}, mismatched {mismatched}")
    return 1 if mismatched or broken else 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
