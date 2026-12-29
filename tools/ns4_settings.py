#!/usr/bin/env python3
"""Print every field of a `.ns4t` settings file, or check the layout against the firmware defaults.

The payload is block tag `0x42` and then the `Edt_Sys_*` fields of the firmware's `Buffer_kSysCom`
list, packed from bit 8 with the stored widths of `docs/research/arm-edit-params.csv`
(`docs/research/settings-file.md`). Fields the firmware does not store are left out.

    python tools/ns4_settings.py Settings.ns4t
    python tools/ns4_settings.py --check "<backup>.ns4b"

`--check` reads the backup's `Settings.ns4t` and compares each field with its firmware default.
"""

from __future__ import annotations

import argparse
import csv
import sys
import zipfile
from pathlib import Path
from typing import NamedTuple

HEADER = 48
# `cbin/settings_file.rs`: payload length, block tag and header schema of the layout read here.
PAYLOAD_LEN, BLOCK_TAG, SCHEMA = 76, 0x42, 0x6C
PARAMS = Path(__file__).resolve().parent.parent / "docs/research/arm-edit-params.csv"

# VERIFIED: the stored fields of `Buffer_kSysCom` in bitstream order, `Edt_Sys_k` dropped; the
# factory file holds the firmware defaults at the resulting positions, checked by
# `python tools/ns4_settings.py --check <backup>.ns4b`.
FIELDS = (
    "LiveMode LivePos_obsolete NumPadEnable FxFollowEnable MemProtect TransposeGlobal FineTune "
    "AudioRoutingDstBusMain AudioRoutingDstBusSubI AudioRoutingDstBusSubII "
    "AudioRoutingDstBusSubIII MIDIGlobal MIDIDualKb MIDIFilterCC_obsolete MIDIFilterPC "
    "MIDIFilterDev MIDIFilterPCExt MIDITransposeAt MIDIVelCurve MIDIOrgA MIDIOrgB MIDIPnoA "
    "MIDIPnoB MIDISynA MIDISynB MIDISynC MIDIExtA MIDIExtB MIDIExtC ExternSoftThru "
    "PedalSustainType PedalSustainFuncR PedalRotorType PedalRotorFunc PedalFootSwitchType "
    "PedalFootSwitch1Func PedalFootSwitch2Func PedalExpressionType PedalExpressionFunc "
    "PedalExpressionGain PedalSwellType_obsolete PedalSwellFunc PedalSwellGain "
    "PedalSustainFuncM PedalSustainFuncL PedalNoiseLevel StringResonanceLevel ToneWheelMode "
    "OrganClickLevel_obsolete OrganTrigPoint VibATGain LeslieHornSpeed LeslieHornAcc "
    "LeslieRotorSpeed LeslieRotorAcc LeslieMicDistance_revA LeslieBalance SeamlessMode_DEV "
    "ProgView OrganClickLevel LivePos MIDIFilterCCNRPN_obsolete MIDIFilterNRPN_obsolete "
    "MIDIOrgSectionEnable MIDIPnoSectionEnable MIDISynSectionEnable MIDIFilterCtrl "
    "MIDIFilterNRPNEnable LEDIntensity AudioRoutingMode AudioRoutingDstOrg "
    "AudioRoutingDstLeslie AudioRoutingDstPnoA AudioRoutingDstPnoB AudioRoutingDstSynA "
    "AudioRoutingDstSynB AudioRoutingDstSynC PedalTripleFuncM PedalTripleFuncL PedalSwellType "
    "PianoFixedVelEnable_DEV"
).split()


class Value(NamedTuple):
    name: str
    bit: int
    width: int
    value: int
    default: int


def params(path: Path = PARAMS) -> dict[str, tuple[int, int, int, int]]:
    """`{name: (min, max, default, width)}` of the `Edt_Sys_*` edit parameters."""
    out = {}
    with path.open(encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            if row["name"].startswith("Edt_Sys_k"):
                width = int(row["w70;w74;w78"].split(";")[1])
                name = row["name"].removeprefix("Edt_Sys_k")
                out[name] = (int(row["min"]), int(row["max"]), int(row["default"]), width)
    return out


def decode(payload: bytes, table: dict[str, tuple[int, int, int, int]]) -> list[Value]:
    """Every stored field of a `.ns4t` payload. A raw value above the maximum is negative."""
    word = int.from_bytes(payload, "big")
    at, out = 8, []
    for name in FIELDS:
        low, high, default, width = table[name]
        raw = (word >> (len(payload) * 8 - at - width)) & ((1 << width) - 1)
        if low < 0 and raw > high:
            raw -= 1 << width
        out.append(Value(name, at, width, raw, default))
        at += width
    return out


def read_file(path: Path) -> bytes:
    """The `.ns4t` payload of a settings file, or of the one in a backup."""
    if path.suffix.lower() == ".ns4b":
        with zipfile.ZipFile(path) as z:
            name = next((n for n in z.namelist() if n.endswith(".ns4t")), None)
            if name is None:
                raise ValueError("the backup holds no settings file")
            data = z.read(name)
    else:
        data = path.read_bytes()
    if len(data) != HEADER + PAYLOAD_LEN or data[:4] != b"CBIN" or data[8:12] != b"ns4t":
        raise ValueError("not a .ns4t settings file")
    schema = int.from_bytes(data[HEADER - 2 : HEADER], "big")
    if schema != SCHEMA or data[HEADER] != BLOCK_TAG:
        raise ValueError(f"unknown settings layout (schema {schema:#06x}, tag {data[HEADER]:#04x})")
    return data[HEADER:]


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("file", type=Path)
    p.add_argument("--check", action="store_true", help="list the fields off their default")
    args = p.parse_args(argv)
    try:
        values = decode(read_file(args.file), params())
    except (ValueError, zipfile.BadZipFile) as e:
        print(f"{args.file}: {e}", file=sys.stderr)
        return 1
    if not args.check:
        for v in values:
            print(f"{v.bit:4} {v.width}  {v.name} = {v.value}")
        return 0
    nonzero = [v for v in values if v.default]
    equal = [v for v in nonzero if v.value == v.default]
    for v in values:
        if v.value != v.default:
            print(f"{v.name}: {v.value}, default {v.default}")
    print(f"{len(equal)} of {len(nonzero)} fields with a nonzero default hold it")
    return 0


if __name__ == "__main__":
    sys.exit(main())
