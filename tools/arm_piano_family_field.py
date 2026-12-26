#!/usr/bin/env python3
"""The sound field that picks the Electric timbre family (`[sound + 0x64B8]`), on the ARM.

Every Electric `.npno` of the backup is loaded and selected through the firmware's own methods
(`arm_piano_load`) and the field is read back. It must equal the file's major version (the u32 at
header offset `0x14` divided by 100).

    python tools/arm_piano_family_field.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b"

Reads the local firmware only; output is derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import struct
import sys
import zipfile
from pathlib import Path

FIELD = 0x64B8
VERSION_AT = 0x14
PREFIX = "Piano/Electric/"
# The helper `0xC00B281C` takes the five-mode family above this major version.
THREE_MODE_MAX = 5


def major_version(header: bytes) -> int:
    """Major version of a `.npno` header (the u32 at `0x14` divided by 100)."""
    return struct.unpack_from("<I", header, VERSION_AT)[0] // 100


def family_modes(field: int) -> int:
    """Number of Electric timbre modes the firmware takes for the field."""
    return 5 if field > THREE_MODE_MAX else 3


def electric_members(names: list[str]) -> list[str]:
    """The Electric piano members of a backup's name list, sorted."""
    return sorted(n for n in names if n.startswith(PREFIX) and n.endswith(".npno"))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast

    with zipfile.ZipFile(ns.ns4b) as archive:
        names = electric_members(archive.namelist())
        majors = []
        for name in names:
            with archive.open(name) as handle:
                majors.append(major_version(handle.read(0x18)))
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    images = {
        i + 1: pl.device_image(pl.read_npno(ns.ns4b, name, limit=1 << 25), "Library.npno")
        for i, name in enumerate(names)
    }
    pl.LibraryStub(images, pl.KIND_FULL).install(emu)
    blob = ast.snapshot(emu)
    bad = 0
    for i, (name, major) in enumerate(zip(names, majors, strict=True)):
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        pl.load_sound(emu, pl.managers(emu)[0], i + 1)
        pl.select_sound(emu, i + 1)
        sound = pl.bound_sound(emu)
        field = emu.read32(sound + FIELD) if sound else -1
        bad += field != major
        print(f"{name[len(PREFIX) :]}: field {field}, file {major}, {family_modes(field)} modes")
    print(f"{len(names)} files, {bad} differ")
    return 1 if bad or not names else 0


if __name__ == "__main__":
    sys.exit(main())
