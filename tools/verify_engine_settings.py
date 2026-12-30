#!/usr/bin/env python3
"""Verify `engine/output_routing.rs` and `engine/settings.rs` against firmware evidence.

Checks three sources (without storing any firmware bytes or dumps in git, D20/D128):

1. `docs/research/arm-edit-params.csv` (always): parameter ranges (`min..=max`) and defaults
   for every System, Sound, and Output menu entry modeled in `engine/output_routing.rs` and
   `engine/settings.rs`.
2. OS v1.66 `bank0_CODE.bin` (when `--image` is given): reads the menu string pointer tables
   at their known offsets and compares the label order against the engine enums / mappings:
   - `TonewheelMode` (`0x2C2D90`): `Clean`, `Vintage 1`, `Vintage 2`
   - `RotaryBalance` (`0x2C2D9C`): `70/30`, `60/40`, `50/50`, `40/60`, `30/70`
   - `Level3` (`0x2C2DB0`): `Low`, `Normal`, `High`
   - Output choices (`0x2C2EC0`): `12`, `34`, `1`, `2`, `3`, `4`, `12+34`
   - Global Rotary choices (`0x2C2EEC`): base 7 + arrow (`\\x85`), `Auto`
   - Per-Program Rotary buses (`0x2C2F10`): `Main`, `Sub I`, `Sub II`, `Sub III`, arrow, `Auto`
   - Per-Program PnoB/SynB/SynC buses (`0x2C2F48`): `Main`, `Sub I`, `Sub II`, `Sub III`, arrow
3. Factory `.ns4b` backup (when `--backup` is given): confirms `Settings.ns4t` holds the
   firmware default for every checked `Edt_Sys_*` field via `tools/ns4_settings.py`.

Usage:
    uv run python tools/verify_engine_settings.py
    uv run python tools/verify_engine_settings.py --image <bank0_CODE.bin> --backup <factory.ns4b>
"""

from __future__ import annotations

import argparse
import csv
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CSV = ROOT / "docs/research/arm-edit-params.csv"
LOAD_BASE = 0xC000_0000

# (csv_name, min, max, default)
EXPECTED_PARAMS: tuple[tuple[str, int, int, int], ...] = (
    # engine/settings.rs
    ("Edt_Sys_kTransposeGlobal", -6, 6, 0),
    ("Edt_Sys_kFineTune", -50, 50, 0),
    ("Edt_Sys_kPedalNoiseLevel", -6, 6, 0),
    ("Edt_Sys_kStringResonanceLevel", -6, 6, 0),
    ("Edt_Sys_kToneWheelMode", 0, 2, 1),
    ("Edt_Sys_kOrganClickLevel", 0, 1, 0),
    ("Edt_Sys_kLeslieBalance", 0, 4, 2),
    ("Edt_Sys_kLeslieHornSpeed", 0, 2, 1),
    ("Edt_Sys_kLeslieHornAcc", 0, 2, 1),
    ("Edt_Sys_kLeslieRotorSpeed", 0, 2, 1),
    ("Edt_Sys_kLeslieRotorAcc", 0, 2, 1),
    # engine/output_routing.rs (System / Global)
    ("Edt_Sys_kAudioRoutingMode", 0, 1, 0),
    ("Edt_Sys_kAudioRoutingDstBusMain", 0, 6, 0),
    ("Edt_Sys_kAudioRoutingDstBusSubI", 0, 6, 1),
    ("Edt_Sys_kAudioRoutingDstBusSubII", 0, 6, 4),
    ("Edt_Sys_kAudioRoutingDstBusSubIII", 0, 6, 5),
    ("Edt_Sys_kAudioRoutingDstOrg", 0, 6, 0),
    ("Edt_Sys_kAudioRoutingDstLeslie", 0, 8, 8),
    ("Edt_Sys_kAudioRoutingDstPnoA", 0, 6, 0),
    ("Edt_Sys_kAudioRoutingDstPnoB", 0, 7, 7),
    ("Edt_Sys_kAudioRoutingDstSynA", 0, 6, 0),
    ("Edt_Sys_kAudioRoutingDstSynB", 0, 7, 7),
    ("Edt_Sys_kAudioRoutingDstSynC", 0, 7, 7),
    # engine/output_routing.rs (Program / Per Program buses)
    ("Edt_Com_kAudioRoutingBusOrg", 0, 3, 0),
    ("Edt_Com_kAudioRoutingBusLeslie", 0, 5, 5),
    ("Edt_Com_kAudioRoutingBusPnoA", 0, 3, 0),
    ("Edt_Com_kAudioRoutingBusPnoB", 0, 4, 4),
    ("Edt_Com_kAudioRoutingBusSynA", 0, 3, 0),
    ("Edt_Com_kAudioRoutingBusSynB", 0, 4, 4),
    ("Edt_Com_kAudioRoutingBusSynC", 0, 4, 4),
)

_BUS_BASE = ("Main", "Sub \xb0", "Sub \xb1", "Sub \xb2")
_OUT_BASE = ("12", "34", "1", "2", "3", "4", "12+34")
_ARROW = "\x85"

# (name, bank0_CODE.bin table offset, expected latin1 C-strings)
EXPECTED_TABLES: tuple[tuple[str, int, tuple[str, ...]], ...] = (
    ("TonewheelMode", 0x2C2D90, ("Clean", "Vintage 1", "Vintage 2")),
    ("RotaryBalance", 0x2C2D9C, ("70/30", "60/40", "50/50", "40/60", "30/70")),
    ("Level3", 0x2C2DB0, ("Low", "Normal", "High")),
    ("OutChoice", 0x2C2EC0, _OUT_BASE),
    ("GlobalRotaryOut", 0x2C2EEC, (*_OUT_BASE, _ARROW, "Auto")),
    ("PerProgramRotaryBus", 0x2C2F10, (*_BUS_BASE, _ARROW, "Auto")),
    ("PerProgramArrowBus", 0x2C2F48, (*_BUS_BASE, _ARROW)),
)


def read_cstr(data: bytes, addr: int, load_base: int = LOAD_BASE) -> str:
    """Read a NUL-terminated latin1 string at virtual address `addr`."""
    off = addr - load_base
    if off < 0 or off >= len(data):
        raise ValueError(f"pointer {addr:#x} out of range (offset {off:#x}, len {len(data):#x})")
    end = data.find(b"\x00", off, min(len(data), off + 64))
    if end == -1:
        raise ValueError(f"unterminated string at {addr:#x}")
    return data[off:end].decode("latin1")


def check_csv(csv_path: Path = DEFAULT_CSV) -> list[str]:
    """Compare `arm-edit-params.csv` rows against `EXPECTED_PARAMS`."""
    rows: dict[str, tuple[int, int, int]] = {}
    with csv_path.open(encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            rows[row["name"]] = (int(row["min"]), int(row["max"]), int(row["default"]))
    errors: list[str] = []
    for name, want_min, want_max, want_def in EXPECTED_PARAMS:
        if name not in rows:
            errors.append(f"csv missing {name}")
            continue
        got = rows[name]
        want = (want_min, want_max, want_def)
        if got != want:
            errors.append(f"csv {name}: got min/max/default={got}, want {want}")
    return errors


def check_tables(data: bytes, load_base: int = LOAD_BASE) -> list[str]:
    """Compare firmware string pointer tables in `bank0_CODE.bin` against `EXPECTED_TABLES`."""
    errors: list[str] = []
    for label, offset, want in EXPECTED_TABLES:
        need = offset + 4 * len(want)
        if need > len(data):
            errors.append(f"table {label} @ {offset:#x}: out of range (len {len(data):#x})")
            continue
        got: list[str] = []
        for i in range(len(want)):
            ptr = struct.unpack_from("<I", data, offset + 4 * i)[0]
            try:
                got.append(read_cstr(data, ptr, load_base))
            except ValueError as exc:
                errors.append(f"table {label}[{i}] @ {offset + 4 * i:#x}: {exc}")
                break
        else:
            if tuple(got) != want:
                errors.append(f"table {label} @ {offset:#x}: got {got!r}, want {list(want)!r}")
    return errors


def check_backup(backup_path: Path, csv_path: Path = DEFAULT_CSV) -> list[str]:
    """Confirm factory `Settings.ns4t` holds firmware defaults for every checked `Edt_Sys_*`."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import ns4_settings

    values = {
        f"Edt_Sys_k{v.name}": v
        for v in ns4_settings.decode(
            ns4_settings.read_file(backup_path), ns4_settings.params(csv_path)
        )
    }
    errors: list[str] = []
    for name, _lo, _hi, want_def in EXPECTED_PARAMS:
        if not name.startswith("Edt_Sys_k"):
            continue
        if name not in values:
            errors.append(f"backup missing {name}")
            continue
        got = values[name].value
        if got != want_def:
            errors.append(f"backup {name}: got {got}, want default {want_def}")
    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    ap.add_argument("--image", type=Path, help="local OS v1.66 bank0_CODE.bin")
    ap.add_argument("--backup", type=Path, help="local factory .ns4b backup")
    args = ap.parse_args(argv)

    errors = check_csv(args.csv)
    checked = [f"csv: {len(EXPECTED_PARAMS)} params"]
    if args.image is not None:
        errors += check_tables(args.image.read_bytes())
        checked.append(f"image: {len(EXPECTED_TABLES)} pointer tables")
    if args.backup is not None:
        errors += check_backup(args.backup, args.csv)
        sys_count = sum(1 for name, *_ in EXPECTED_PARAMS if name.startswith("Edt_Sys_k"))
        checked.append(f"backup: {sys_count} factory defaults")

    if errors:
        for err in errors:
            print(f"FAIL: {err}", file=sys.stderr)
        return 1
    print("OK:", ", ".join(checked), "(0 mismatches)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
