#!/usr/bin/env python3
"""Verify `engine/midi_menu.rs` and `engine/pedal_jack.rs` metadata against OS v1.66 evidence.

Checks (zero firmware bytes or disassembly emitted, D20 / D128):
1. `docs/research/arm-edit-params.csv` parameter ranges and firmware defaults for the MIDI menu
   (`Edt_Sys_kMIDI*`) and pedal type/gain settings (`Edt_Sys_kPedal*`).
   Note: `Edt_Sys_kMIDIFilterCtrl` (`0x6e`) defaults to `3` (`Send & Receive`) in OS v1.66, while
   only the obsolete `Edt_Sys_kMIDIFilterCC_obsolete` (`0x70`) defaults to `0` (`Off`).
2. `crates/nord-core/src/engine/pedal_jack.rs` constants (`SP2_SCALE`, `FULL_SCALE`, `GAIN_BASE`)
   and float law error bounds against the firmware integer laws in `panel-analog-inputs.md` s4/s8.
3. The Rust enums (declaration and `from_index`) list the entries in the order of these tables.
4. Optional OS v1.66 `bank0_CODE.bin` pointer tables (when present):
   - `MidiMode` table at `0xC02B65CC` (`Off`, `Send`, `Receive`, `Send & Receive`).
   - `ControlPedalType` table at `0xC02C3034` (6 entries).
   - `SwellPedalType` table at `0xC02C3074` (5 entries, no SP-2).

Usage:
    uv run python tools/verify_midi_menu_pedal_jack.py
    uv run python tools/verify_midi_menu_pedal_jack.py --code target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PARAMS_CSV = ROOT / "docs/research/arm-edit-params.csv"
MIDI_MENU_RS = ROOT / "crates/nord-core/src/engine/midi_menu.rs"
PEDAL_JACK_RS = ROOT / "crates/nord-core/src/engine/pedal_jack.rs"
DEFAULT_CODE = ROOT / "target/fw_unpacked/bank0_CODE.bin"

BASE_VA = 0xC0000000
V166_IMAGE_LEN = 5_499_504

# Expected (min, max, default) from OS v1.66 `docs/research/arm-edit-params.csv`.
EXPECTED_PARAMS: dict[str, tuple[int, int, int]] = {
    "Edt_Sys_kMIDILocalControl": (0, 1, 1),
    "Edt_Sys_kMIDIOrgSectionEnable": (0, 1, 0),
    "Edt_Sys_kMIDIPnoSectionEnable": (0, 1, 0),
    "Edt_Sys_kMIDISynSectionEnable": (0, 1, 0),
    "Edt_Sys_kMIDIFilterNRPNEnable": (0, 1, 1),
    "Edt_Sys_kMIDIFilterCtrl": (0, 3, 3),
    "Edt_Sys_kMIDIFilterDev": (0, 3, 3),
    "Edt_Sys_kMIDIFilterPC": (0, 3, 3),
    "Edt_Sys_kMIDIFilterPCExt": (0, 3, 3),
    "Edt_Sys_kMIDITransposeAt": (0, 1, 0),
    "Edt_Sys_kMIDIFilterCC_obsolete": (0, 3, 0),
    "Edt_Sys_kPedalExpressionType": (0, 5, 0),
    "Edt_Sys_kPedalSwellType": (0, 4, 0),
    "Edt_Sys_kPedalExpressionGain": (0, 9, 0),
    "Edt_Sys_kPedalSwellGain": (0, 9, 0),
}

MIDI_MODE_TABLE_VA = 0xC02B65CC
CONTROL_PEDAL_TABLE_VA = 0xC02C3034
SWELL_PEDAL_TABLE_VA = 0xC02C3074

EXPECTED_MIDI_MODES = ("Off", "Send", "Receive", "Send & Receive")
EXPECTED_CONTROL_PEDALS = (
    "Nord EP",
    "Roland EV7",
    "Yamaha FC7",
    "Korg",
    "Fatar SL",
    "Nord SP-2",
)
EXPECTED_SWELL_PEDALS = EXPECTED_CONTROL_PEDALS[:5]


# Rust variant name -> menu label in the firmware tables.
RUST_LABELS = {
    "Off": "Off",
    "Send": "Send",
    "Receive": "Receive",
    "SendReceive": "Send & Receive",
    "NordEp": "Nord EP",
    "RolandEv7": "Roland EV7",
    "YamahaFc7": "Yamaha FC7",
    "Korg": "Korg",
    "FatarSl": "Fatar SL",
    "NordSp2": "Nord SP-2",
}


def parse_rust_menu_order(path: Path, enum: str) -> tuple[list[str], list[str]]:
    """Return the labels of `enum` in declaration order and in `from_index` order."""
    src = re.sub(r"//[^\n]*", "", path.read_text(encoding="utf-8"))
    decl = re.search(rf"pub enum {enum}\s*\{{(.*?)\}}", src, re.S)
    impl = re.search(rf"impl {enum}\s*\{{.*?fn from_index\(.*?\n    \}}", src, re.S)
    if decl is None or impl is None:
        raise ValueError(f"enum {enum} or its from_index not found in {path}")
    declared = re.findall(r"^\s*(\w+)\s*,", decl.group(1), re.M)
    indexed = re.findall(r"Self::(\w+)", impl.group(0))
    return (
        [RUST_LABELS.get(v, v) for v in declared],
        [RUST_LABELS.get(v, v) for v in indexed],
    )


def verify_rust_menu_orders(
    midi_menu: Path = MIDI_MENU_RS, pedal_jack: Path = PEDAL_JACK_RS
) -> list[str]:
    """Check the shipping enums list the entries in the firmware table order.

    Swell types have no Rust enum, so only the image table is checked for them.
    """
    checks = (
        (midi_menu, "MidiMode", EXPECTED_MIDI_MODES),
        (pedal_jack, "ControlPedalType", EXPECTED_CONTROL_PEDALS),
    )
    errors: list[str] = []
    for path, enum, expected in checks:
        for how, got in zip(("declaration", "from_index"), parse_rust_menu_order(path, enum)):
            if tuple(got) != expected:
                errors.append(f"{enum} {how} order: expected {expected}, got {tuple(got)}")
    return errors


def load_edit_params(path: Path = PARAMS_CSV) -> dict[str, tuple[int, int, int]]:
    """Return `{name: (min, max, default)}` from `arm-edit-params.csv`."""
    out: dict[str, tuple[int, int, int]] = {}
    with path.open(encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            out[row["name"]] = (int(row["min"]), int(row["max"]), int(row["default"]))
    return out


def verify_edit_params(path: Path = PARAMS_CSV) -> list[str]:
    """Compare `EXPECTED_PARAMS` against `arm-edit-params.csv`; return list of errors."""
    table = load_edit_params(path)
    errors: list[str] = []
    for name, expected in EXPECTED_PARAMS.items():
        got = table.get(name)
        if got != expected:
            errors.append(f"param {name}: expected {expected}, got {got}")
    return errors


def parse_pedal_jack_constants(path: Path = PEDAL_JACK_RS) -> dict[str, float]:
    """Parse `SP2_SCALE`, `FULL_SCALE`, `GAIN_BASE` f32 constants from `pedal_jack.rs`."""
    src = path.read_text(encoding="utf-8")
    out: dict[str, float] = {}
    for name in ("SP2_SCALE", "FULL_SCALE", "GAIN_BASE"):
        m = re.search(rf"const\s+{name}\s*:\s*f32\s*=\s*([0-9]+(?:\.[0-9]+)?)\s*;", src)
        if m is None:
            raise ValueError(f"constant {name} not found in {path}")
        out[name] = float(m.group(1))
    return out


def verify_pedal_jack_laws(path: Path = PEDAL_JACK_RS) -> tuple[float, float, list[str]]:
    """Check `pedal_jack.rs` constants against the firmware integer laws.

    Returns `(max_sp2_7bit_err, max_gain_8bit_err, errors)`.
    """
    consts = parse_pedal_jack_constants(path)
    sp2_scale = consts["SP2_SCALE"]
    full_scale = consts["FULL_SCALE"]
    gain_base = consts["GAIN_BASE"]
    errors: list[str] = []

    if (sp2_scale, full_scale, gain_base) != (272.0, 255.0, 64.0):
        errors.append(f"unexpected constants: {consts}")

    max_sp2_err = 0.0
    for raw in range(256):
        fw = (255 - min(255, (raw * 272) // 255)) >> 1
        fw = min(127, fw)
        travel = 1.0 - raw / full_scale
        model = max(0.0, min(1.0, (sp2_scale * travel - (sp2_scale - full_scale)) / full_scale))
        max_sp2_err = max(max_sp2_err, abs(model * 127.0 - fw))

    max_gain_err = 0.0
    for g in range(10):
        k = (gain_base + g) / gain_base
        for raw in range(256):
            x = raw * (g + 64)
            level = 255 if x >= 0x3FC0 else x >> 6
            sp2_fw = 255 - min(255, (level * 272) // 255)
            up = raw / full_scale
            ep_model = max(0.0, min(1.0, up * k)) * full_scale
            t = 1.0 - max(0.0, min(1.0, up * k))
            sp2_model = (
                max(0.0, min(1.0, (sp2_scale * t - (sp2_scale - full_scale)) / full_scale))
                * full_scale
            )
            max_gain_err = max(max_gain_err, abs(ep_model - level), abs(sp2_model - sp2_fw))

    if max_sp2_err > 1.0:
        errors.append(f"SP-2 max 7-bit error {max_sp2_err:.4f} > 1.0")
    if max_gain_err > 2.0:
        errors.append(f"GAIN max 8-bit error {max_gain_err:.4f} > 2.0")
    return max_sp2_err, max_gain_err, errors


def read_c_string_table(
    code: bytes, table_va: int, count: int, base_va: int = BASE_VA
) -> list[str]:
    """Read `count` null-terminated ASCII strings from a table of little-endian pointers."""
    off = table_va - base_va
    out: list[str] = []
    for i in range(count):
        ptr = struct.unpack_from("<I", code, off + 4 * i)[0]
        s_off = ptr - base_va
        end = code.find(b"\x00", s_off, s_off + 64)
        if s_off < 0 or end < 0:
            raise ValueError(f"invalid string pointer {ptr:#x} at entry {i} of {table_va:#x}")
        out.append(code[s_off:end].decode("ascii"))
    return out


def verify_code_tables(code: bytes, base_va: int = BASE_VA) -> list[str]:
    """Verify `MidiMode`, `ControlPedalType`, and `SwellPedalType` tables in OS v1.66 image."""
    errors: list[str] = []
    checks = (
        ("MidiMode", MIDI_MODE_TABLE_VA, EXPECTED_MIDI_MODES),
        ("ControlPedalType", CONTROL_PEDAL_TABLE_VA, EXPECTED_CONTROL_PEDALS),
        ("SwellPedalType", SWELL_PEDAL_TABLE_VA, EXPECTED_SWELL_PEDALS),
    )
    for label, va, expected in checks:
        got = tuple(read_c_string_table(code, va, len(expected), base_va=base_va))
        if got != expected:
            errors.append(f"{label} @ {va:#x}: expected {expected}, got {got}")
    return errors


def verify_midi_menu_defaults(path: Path = MIDI_MENU_RS) -> list[str]:
    """Check `MidiMenuSettings::default()` matches OS v1.66 `arm-edit-params.csv`."""
    src = path.read_text(encoding="utf-8")
    checks = (
        ("local_control: true", "local_control"),
        ("sect_on: [false; 3]", "sect_on"),
        ("nrpn: true", "nrpn"),
        ("ctrl: MidiMode::SendReceive", "ctrl"),
        ("dev: MidiMode::SendReceive", "dev"),
        ("pc: MidiMode::SendReceive", "pc"),
        ("pc_ext: MidiMode::SendReceive", "pc_ext"),
        ("transpose_at: TransposeAt::In", "transpose_at"),
    )
    return [
        f"midi_menu.rs missing default {label}" for needle, label in checks if needle not in src
    ]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--params", type=Path, default=PARAMS_CSV)
    ap.add_argument("--code", type=Path, default=DEFAULT_CODE)
    args = ap.parse_args(argv)

    errors: list[str] = []
    errors.extend(verify_edit_params(args.params))
    errors.extend(verify_midi_menu_defaults())
    errors.extend(verify_rust_menu_orders())
    sp2_err, gain_err, law_errors = verify_pedal_jack_laws()
    errors.extend(law_errors)

    print(
        f"arm-edit-params.csv: {len(EXPECTED_PARAMS)} params checked; "
        f"pedal_jack: max_sp2_7bit_err={sp2_err:.4f}, max_gain_8bit_err={gain_err:.4f}"
    )

    if args.code.is_file():
        code = args.code.read_bytes()
        if len(code) != V166_IMAGE_LEN:
            print(f"code tables: skipped (image size {len(code)} != {V166_IMAGE_LEN})")
        else:
            errors.extend(verify_code_tables(code))
            print(
                f"code tables (OS v1.66): MidiMode ({len(EXPECTED_MIDI_MODES)}), "
                f"ControlPedalType ({len(EXPECTED_CONTROL_PEDALS)}), "
                f"SwellPedalType ({len(EXPECTED_SWELL_PEDALS)}) checked"
            )
    else:
        print(f"code tables: skipped ({args.code} absent)")

    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    print("OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
