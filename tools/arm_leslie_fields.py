#!/usr/bin/env python3
"""Which program bits set the rotor speed at a firmware recall (v1.66).

`cases` writes copies of one `.ns4p` with the rotary fields of the organ block patched. Each copy
is then recalled by the ARM with `arm_dsp_capture.py one`, and `show` prints the rotor, horn and
follower words that every capture ends with (PNO core 1; `-` is no write).

    python -I tools/arm_leslie_fields.py cases program.ns4p target/leslie_cases
    C=target/fw_unpacked
    for f in target/leslie_cases/*.ns4p; do
        uv run --with unicorn --with capstone python tools/arm_dsp_capture.py one \\
            $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \\
            --out target/leslie_cap "$f"
    done
    python tools/arm_leslie_fields.py show target/leslie_cap

`--eeprom` is the image of `arm_store.py store`. Result: `docs/research/leslie-program-fields.md`.
"""

from __future__ import annotations

import argparse
import gzip
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arm_leslie_recall as alr
import arm_vibrato_types as avt

#: `(first bit inside the organ block, width)`.
FIELDS = {
    "old_speed": (81, 2),
    "preset": (115, 4),
    "mic": (119, 1),
    "stop_mode": (122, 1),
    "fast": (123, 1),
}

#: One change each against `base` (slow, no stop mode), and two combinations.
CASES = {
    "base": {"old_speed": 1, "stop_mode": 0, "fast": 0, "preset": 0, "mic": 0},
    "old_stop": {"old_speed": 0},
    "old_fast": {"old_speed": 3},
    "fast": {"fast": 1},
    "stop_mode": {"stop_mode": 1},
    "stop_mode_fast": {"stop_mode": 1, "fast": 1},
    "preset": {"stop_mode": 1, "preset": 5},
    "mic": {"mic": 1},
}


def patch(program: bytes, values: dict[str, int]) -> bytes:
    """`program` with the named fields of [`FIELDS`] set."""
    out = bytearray(program)
    for name, value in values.items():
        first, width = FIELDS[name]
        if not 0 <= value < 1 << width:
            raise ValueError(f"value {value} does not fit {name}")
        for i in range(width):
            bit = first + i
            byte, mask = avt.ORGAN_OFFSET + bit // 8, 0x80 >> (bit % 8)
            out[byte] = (out[byte] & ~mask) | (mask if value >> (width - 1 - i) & 1 else 0)
    return bytes(out)


def write_cases(program: Path, out: Path) -> list[Path]:
    """One `.ns4p` per case of [`CASES`] under `out`."""
    data = program.read_bytes()
    out.mkdir(parents=True, exist_ok=True)
    files = []
    for name, change in CASES.items():
        path = out / f"{name}.ns4p"
        path.write_bytes(patch(data, CASES["base"] | change))
        files.append(path)
    return files


def speed_words(captures: list[Path]) -> list[str]:
    """One line per capture: the last rotor, horn and follower word."""
    rows = []
    for path in sorted(captures):
        with gzip.open(path, "rt") as f:
            words = alr.last_words(f)
        cells = [f"{words[n]:#x}" if n in words else "-" for n in ("rotor", "horn", "follower")]
        rows.append(f"{path.name.removesuffix('.txt.gz')} {' '.join(cells)}")
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    cases = sub.add_parser("cases")
    cases.add_argument("program", type=Path)
    cases.add_argument("out", type=Path)
    sub.add_parser("show").add_argument("captures", type=Path)
    ns = ap.parse_args(argv)
    if ns.command == "cases":
        for path in write_cases(ns.program, ns.out):
            print(path)
    else:
        print("\n".join(speed_words(list(ns.captures.glob("*.txt.gz")))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
