#!/usr/bin/env python3
"""Conversion laws of the analog inputs (mod wheel, expression pedal, aftertouch) of the host
firmware: the pure models, and a check that calls the firmware's own conversion functions on
synthetic inputs (no boot needed).

    uv run --with unicorn python tools/arm_analog_laws.py check target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin

The expression pedal needs a detected pedal to run inside the firmware, which the harness does not
have, so only the function is checked. The addresses are OS v1.66 only (not in
`docs/research/data/arm-addr-v166-v168.csv`): another image is refused.
Evidence: `docs/research/panel-analog-inputs.md`.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

# VERIFIED (disassembly, run by `check` on OS v1.66): conversion methods (vtable slot 0).
WHEEL_CONVERT = 0xC0071FA8
EXPRESSION_CONVERT = 0xC0071BE8
AFTERTOUCH_CONVERT = 0xC0071F74
# VERIFIED (same): object fields read by the functions.
PEDAL_TYPE, PEDAL_SUBTYPE, PEDAL_GAIN, PEDAL_REFERENCE = 0x38, 0x3C, 0x40, 0x4C
TOUCH_TABLES = (0x38, 0x238)
# VERIFIED (`nord-arm` `Layout::V166.image_len`): size of the v1.66 `bank0_CODE.bin`.
V166_IMAGE_LEN = 5_499_504
# Scratch RAM past the firmware's BSS (the same window as `arm_panel.py`).
OBJECT, SAMPLE = 0xC0F10000, 0xC0F11000


def require_v166(image_len: int) -> None:
    """Stops on an image the addresses above do not belong to."""
    if image_len != V166_IMAGE_LEN:
        raise SystemExit(f"OS v1.66 only: bank0_CODE.bin is {image_len} bytes")


def wheel(raw: int) -> int:
    """Mod wheel: the 7 high bits of the 8 bit sample."""
    return raw >> 1


def expression(raw: int, kind: int, subtype: int, gain: int, reference: int) -> int:
    """Expression pedal (0..127). `kind` and `subtype` are the detected pedal, `gain` the pedal
    gain setting, `reference` the measured full-scale sample used by kind 3."""
    scaled = raw * (gain + 64)
    if scaled >= 0x3FC0:
        if kind != 3:
            return 127
        level = 255
    else:
        level = scaled >> 6
    if kind == 3:
        if subtype == 0:
            level = 255 - max(0, min(255, level * 272 // reference))
        else:
            level = level * 255 // reference
    return min(level >> 1, 127)


def aftertouch(first: int, second: int, table_a: list[int], table_b: list[int]) -> int:
    """Aftertouch: the larger of two calibrated sensors, each table indexed by `sample >> 1`."""
    return min(max(table_a[first >> 1], table_b[second >> 1]), 127)


def check(code: Path, sram: Path | None) -> int:  # pragma: no cover - needs firmware
    import arm_emu as ae

    require_v166(code.stat().st_size)
    emu = ae.load_firmware(code, sram)

    def put(*sample: int) -> None:
        emu.write_bytes(SAMPLE, bytes(sample))

    bad = total = 0
    for raw in range(256):
        put(raw, 0)
        total += 1
        bad += emu.call(WHEEL_CONVERT, OBJECT, SAMPLE) != wheel(raw)
    print(f"wheel: {total} inputs, {bad} differ")
    failed, bad, total = bad, 0, 0
    for kind in (0, 1, 2, 3):
        for subtype in (0, 1):
            for gain in (0, 16, 64, 127):
                for reference in (192, 255):
                    for off, value in (
                        (PEDAL_TYPE, kind),
                        (PEDAL_SUBTYPE, subtype),
                        (PEDAL_GAIN, gain),
                        (PEDAL_REFERENCE, reference),
                    ):
                        emu.write32(OBJECT + off, value)
                    for raw in range(256):
                        put(raw)
                        total += 1
                        got = emu.call(EXPRESSION_CONVERT, OBJECT, SAMPLE)
                        bad += got != expression(raw, kind, subtype, gain, reference)
    print(f"expression: {total} inputs, {bad} differ")
    failed, bad, total = failed + bad, 0, 0
    # Synthetic calibration tables. The first pair stays below 127, so the result shows which
    # sensor and table were read (each sensor wins part of the cases); the second only clips.
    varied = ([(3 * i) % 101 for i in range(128)], [(7 * i) % 97 for i in range(128)])
    clipping = ([200] * 128, [i for i in range(128)])
    for tables in (varied, clipping):
        for base, table in zip(TOUCH_TABLES, tables, strict=True):
            for i, value in enumerate(table):
                # the function indexes words from the object: (0xE + i) and (0x8E + i)
                emu.write32(OBJECT + base + 4 * i, value)
        for first in range(0, 256, 5):
            for second in range(0, 256, 5):
                put(first, second)
                total += 1
                got = emu.call(AFTERTOUCH_CONVERT, OBJECT, SAMPLE)
                bad += got != aftertouch(first, second, *tables)
    print(f"aftertouch: {total} inputs, {bad} differ")
    return int(bool(failed + bad))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check", help="compare the models with the firmware functions")
    c.add_argument("image", type=Path)
    c.add_argument("sram", type=Path, nargs="?")
    ns = ap.parse_args(argv)
    return check(ns.image, ns.sram)


if __name__ == "__main__":
    sys.exit(main())
