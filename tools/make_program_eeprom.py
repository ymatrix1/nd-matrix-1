#!/usr/bin/env python3
"""Write the ARM EEPROM image that boots the firmware with a given `.ns4p` stored as its program.

The golden harness (`crates/nord-lle/src/golden/`) takes a scenario's program from
`DIR/arm/<file>` (`scenario::SAMPLE_EEPROM` = `eeprom-sample.bin`): the ARM decides which chip a
key sounds on, so a scenario cannot force one, but it can boot with a program that addresses it.
The record patching is `arm_program_load.build_image` (OQ25, `engine-routing.md` s7); nothing
here boots the firmware, so it needs neither unicorn nor the unpacked images.

    python tools/make_program_eeprom.py target/oled/eeprom.bin \
        "factory_programs/Program/Bank A/Acoustic Guitar.ns4p" "$NS4_LLE_DIR/arm/eeprom-sample.bin"

With `-` as the base image and as the program it writes the blank image itself, which the
`fw_values_*` tests of `nord-lle` read:

    python tools/make_program_eeprom.py - - "$NS4_LLE_DIR/arm/eeprom-blank.bin"

With `-` as the base image no Store session is needed: the tool starts from a blank store that
holds one record slot ([`blank_base`]). Such an image boots the firmware and plays the stored
program (`docs/research/sharc-lle-realtime.md`, section "All eight cores together").

The result is derived data under a git-ignored directory, never committed (D20, D128).
"""

from __future__ import annotations

import argparse
import struct
from pathlib import Path

import arm_i2c as ai
import arm_program_load as apl
import arm_store as st

NAME_MAX = 23  # the stored record name field (`apl.patch_stream` refuses a longer one)
# VERIFIED (`arm_store.py`, record layout): the 8-byte volume header, and inside a record the tag
# `p4sn` after the name, then 4 zeros and the word 0x11.
VOLUME_HEADER = struct.pack("<II", st.VOLUME_MAGIC, 1)
TAG_OFFSET = st.NAME_OFFSET + st.NAME_BYTES


def blank_base() -> bytes:
    """A 256 KB image whose program volume holds one empty record; everything else is erased.

    EMPIRICAL (OS v1.66): the firmware boots on it and recalls the record that `make_image` puts
    there. The last 4 bytes of the record header stay 0, unlike a record the firmware stored.
    """
    stream = bytearray(apl.STREAM_SIZE + 8)
    struct.pack_into("<I", stream, 0, apl.STREAM_SIZE)
    stream[TAG_OFFSET : TAG_OFFSET + 4] = b"p4sn"
    struct.pack_into("<I", stream, TAG_OFFSET + 8, 0x11)
    volume = bytearray(b"\xff" * ai.EEPROM_SIZE)
    volume[: len(VOLUME_HEADER)] = VOLUME_HEADER
    pages = st.pack_clusters(bytes(stream))
    volume[st.CLUSTER_BASE : st.CLUSTER_BASE + len(pages)] = pages
    rest = [b"\xff" * ai.EEPROM_SIZE] * (ai.EEPROM_COUNT - 1)
    return st.join_image([bytes(volume), *rest])


def make_image(eeprom: bytes, program: bytes, name: str) -> bytes:
    """`eeprom` with `program` stored as its record; the name is cut to the record's field."""
    return apl.build_image(eeprom, program, name[:NAME_MAX])


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("eeprom", type=Path, help="base image (`arm_store.py store` output), or -")
    ap.add_argument("program", type=Path, help="the `.ns4p` to store, or - for none")
    ap.add_argument("out", type=Path)
    ns = ap.parse_args(argv)
    base = blank_base() if str(ns.eeprom) == "-" else ns.eeprom.read_bytes()
    empty = str(ns.program) == "-"
    image = base if empty else make_image(base, ns.program.read_bytes(), ns.program.stem)
    ns.out.parent.mkdir(parents=True, exist_ok=True)
    ns.out.write_bytes(image)
    stored = "none" if empty else repr(ns.program.stem[:NAME_MAX])
    print(f"{ns.out}: {len(image)} bytes, program {stored}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
