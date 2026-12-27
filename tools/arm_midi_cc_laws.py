#!/usr/bin/env python3
"""Which panel parameter each incoming MIDI controller drives in the booted ARM firmware.

Sends controllers into the MIDI parser through UART2 (`arm_keydown` rig) and records

* `map`: for CC 0..127, every edit id the value store setter is called with (`0xC00D051C` for the
  organ / piano / synth stores, `0xC011AED0` for the others: `(store, key, &id, flags)`);
* `laws`: for the controllers of `crates/nord-core/src/engine/firmware_cc.rs`, the value cell read
  back after every CC value `0..127`, checked against `min + (v * (max - min + 1)) >> 7`;
* `pan`: the FX core words CC10 writes, checked against `min(127 - v, 63) / 63` (left) and
  `min(v, 64) / 64` (right) of the centre value.

Output is derived numbers and firmware parameter names only (D20 / D128).

    uv run --with unicorn python tools/arm_midi_cc_laws.py map target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --cache target/midi-cc.snap --out target/cc-map.csv
    uv run --with unicorn python tools/arm_midi_cc_laws.py laws ... --cache target/midi-cc.snap
    uv run --with unicorn python tools/arm_midi_cc_laws.py pan ... --cache target/midi-cc.snap

`map` counts setter calls, so it also lists controllers without a readable value cell (CC106, 111),
which the value-cell diff of `arm_midi_cc.py` (`docs/research/midi-cc-firmware.md`) does not see.

Evidence and limits: `docs/research/undocumented-midi-cc.md`.
"""

from __future__ import annotations

import argparse
import csv
import struct
import sys
from pathlib import Path

import arm_edit_capture as ec
import arm_emu as ae
import arm_keydown as kd

PARAMS_CSV = Path(__file__).resolve().parents[1] / "docs/research/arm-edit-params.csv"
# VERIFIED (run): controller -> (edit id, min, max) of the value cells `laws` reads.
LAWS = {45: (261, 0, 127), 46: (262, 0, 50), 58: (290, -60, 60)}
PAN_CC = 10
TICKS = 30


def knob(value: int, lo: int, hi: int) -> int:
    """The firmware's knob law."""
    return lo + ((value * (hi - lo + 1)) >> 7)


def balance(value: int) -> tuple[float, float]:
    """CC10 gains `(left, right)` relative to the centre value."""
    return min(127 - value, 63) / 63, min(value, 64) / 64


def signed(word: int) -> int:
    return word - (1 << 32) if word >> 31 else word


def as_float(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def param_names(path: Path) -> dict[int, str]:
    """`{edit id: name}` of `arm-edit-params.csv`."""
    with path.open(encoding="utf-8") as fh:
        return {int(r["id"], 0): r["name"] for r in csv.DictReader(fh)}


def law_errors(cells: list[int], lo: int, hi: int) -> list[int]:
    """The CC values whose read-back cell differs from [`knob`]."""
    return [v for v, got in enumerate(cells) if got != knob(v, lo, hi)]


def balance_error(words: list[dict[int, float]]) -> float:
    """Largest distance of `words[v][address]` from the balance law.

    `words[64]` gives each address its centre value; an address is a left or a right word,
    whichever side of [`balance`] fits it better.
    """
    worst = 0.0
    for address, centre in words[64].items():
        sides = [
            max(abs(row[address] - centre * balance(v)[s]) for v, row in enumerate(words))
            for s in (0, 1)
        ]
        worst = max(worst, min(sides))
    return worst


class Probe:  # pragma: no cover - needs the local firmware
    def __init__(self, code: Path, sram: Path, cache: Path | None):
        self.rig = kd.build_rig(code, sram, cache)
        emu = self.emu = self.rig.emu
        self.stores = ec.find_stores(emu)
        self.ids: list[int] = []

        def on_set(uc, _a, _s, _u) -> None:  # noqa: ANN001
            r2 = uc.reg_read(emu._u.arm_const.UC_ARM_REG_R2)
            edit_id = emu.read32(r2)
            if edit_id not in self.ids:
                self.ids.append(edit_id)

        for setter in ec.STORE_SETTERS:
            emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_set, begin=setter, end=setter)
        self.rig.tick(200)

    def send(self, controller: int, value: int, ticks: int = TICKS) -> list[ae.Message]:
        self.ids.clear()
        self.rig.send(bytes([0xB0, controller, value]))
        return [m for _, m in self.rig.tick(ticks)]

    def cells(self, edit_id: int) -> list[int]:
        out = []
        for store in self.stores:
            cell = ec.value_cell(self.emu, store.address, edit_id)
            if cell is not None:
                out.append(signed(self.emu.read32(cell)))
        return out


def run_map(probe: Probe, names: dict[int, str], out: Path | None) -> None:  # pragma: no cover
    rows = [("cc", "parameters")]
    for controller in range(128):
        seen: list[int] = []
        for value in (100, 0):
            probe.send(controller, value)
            seen += [i for i in probe.ids if i not in seen]
        if seen:
            rows.append((controller, " ".join(names.get(i, hex(i)) for i in sorted(seen))))
    text = "".join(f"{a},{b}\n" for a, b in rows)
    if out:
        out.write_text(text, encoding="utf-8")
    print(text, end="")


def run_laws(probe: Probe) -> int:  # pragma: no cover - needs the local firmware
    bad = 0
    for controller, (edit_id, lo, hi) in LAWS.items():
        start = probe.cells(edit_id)
        rows = []
        for value in range(128):
            probe.send(controller, value, 12)
            rows.append(probe.cells(edit_id))
        # the cells that move are the focused layer's
        moved = [k for k in range(len(start)) if len({r[k] for r in rows}) > 1]
        errors = [law_errors([r[k] for r in rows], lo, hi) for k in moved]
        worst = max((len(e) for e in errors), default=128)
        bad += worst
        print(f"cc{controller}: {len(moved)} cells, {worst} of 128 values off")
    return 1 if bad else 0


def run_pan(probe: Probe) -> int:  # pragma: no cover - needs the local firmware
    state: dict[int, float] = {}

    def send(value: int) -> None:
        for m in probe.send(PAN_CC, value, 20):
            if m.chip == "FX":
                state[(m.core, m.dm_word)] = as_float(m.word2)

    for value in (0, 127, 64):
        send(value)
    words = []
    for value in range(128):
        send(value)
        words.append(dict(state))
    error = balance_error(words)
    for (core, address), gain in sorted(words[64].items()):
        print(f"FX core {core} {address:#x}: centre {gain:.6f}")
    print(f"max error over 128 values: {error:.3g}")
    return 1 if error > 1e-6 else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("command", choices=["map", "laws", "pan"])
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    probe = Probe(args.image, args.sram, args.cache)
    if args.command == "map":
        run_map(probe, param_names(PARAMS_CSV), args.out)
        return 0
    return run_laws(probe) if args.command == "laws" else run_pan(probe)


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
