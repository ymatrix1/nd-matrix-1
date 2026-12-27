#!/usr/bin/env python3
"""What `tools/hw_compare.py` hands to `lle_engine_run` for one segment.

Without this the exact engine rendered digital silence: it booted the image directory's own EEPROM
(not the segment's program), got no sound files, and keys at tick 0 were lost. Evidence:
`docs/research/lle-hw-compare-silence.md`.
"""

from __future__ import annotations

import shutil
import zipfile
from pathlib import Path, PurePosixPath
from typing import Any

import make_program_eeprom as mpe

#: Seconds of engine time before the first note, trimmed from the render. EMPIRICAL (OS v1.66,
#: A:64 Tiny Transistor): a key at tick 0, 1, 24 or 240 gives an all-zero host buffer, at tick
#: 1,200 and later it sounds (`docs/research/lle-hw-compare-silence.md`). 0.5 s also passes the
#: piano library bind at ARM tick 900.
LEAD_S = 0.5

#: Keys a segment's ``lle`` block may carry: backup entry paths of the sounds its program uses.
SOUND_KEYS = ("library", "sample")

#: Flags of every render. ``--keep-boot-ports`` delivers the boot recall's DSP words (D352),
#: ``--volume 127`` is the volume event without which the FX cores put out zero, and the firmware
#: routing is the one that carries the organ, synth and piano programs
#: (`docs/research/lle-fx-routing.md`).
BASE_FLAGS = ("--keep-boot-ports", "--volume", "127", "--fx-routing", "firmware")


def check_sounds(seg: dict[str, Any]) -> dict[str, str]:
    """The ``lle`` block of a segment, rejecting keys the tool would silently ignore."""
    sounds = seg.get("lle", {})
    unknown = sorted(set(sounds) - set(SOUND_KEYS))
    if unknown:
        raise ValueError(f"segment {seg['id']}: unknown lle keys {unknown}")
    return dict(sounds)


def extract(backup: str | Path, entry: str, dest: Path) -> Path:
    """Backup entry ``entry`` as ``dest/<file name>``; an existing file of the same size is kept."""
    out = dest / PurePosixPath(entry).name
    with zipfile.ZipFile(backup) as z:
        info = z.getinfo(entry)
        if not (out.is_file() and out.stat().st_size == info.file_size):
            dest.mkdir(parents=True, exist_ok=True)
            with z.open(info) as src, out.open("wb") as dst:
                shutil.copyfileobj(src, dst)
    return out


def program_dir(lle_dir: str | Path, backup: str | Path, entry: str, dest: Path) -> Path:
    """A copy of the image directory whose ``arm/eeprom.bin`` holds the program ``entry``.

    ``dest`` is rebuilt on every call, so it never keeps images of an earlier run.
    """
    with zipfile.ZipFile(backup) as z:
        program = z.read(entry)
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(lle_dir, dest, ignore=shutil.ignore_patterns("eeprom*.bin"))
    image = mpe.make_image(mpe.blank_base(), program, PurePosixPath(entry).stem)
    (dest / "arm").mkdir(exist_ok=True)
    (dest / "arm" / "eeprom.bin").write_bytes(image)
    return dest


def sound_args(
    backup: str | Path, seg: dict[str, Any], dest: Path
) -> tuple[list[str], dict[str, str]]:
    """``(flags, environment)`` that give ``lle_engine_run`` the segment's sound files.

    A piano needs the file twice: ``--library`` binds it on the ARM and ``--npno`` is the sample
    DSP's flash. ``NS4_LLE_IIR_ACCEL=1`` runs the piano's post stage filter; without it the
    stage is silent (`docs/research/lle-hw-compare-silence.md`).
    """
    sounds = check_sounds(seg)
    flags: list[str] = []
    env: dict[str, str] = {}
    if "library" in sounds:
        npno = str(extract(backup, sounds["library"], dest))
        flags += ["--library", npno, "--npno", npno]
        env["NS4_LLE_IIR_ACCEL"] = "1"
    if "sample" in sounds:
        flags += ["--sample", str(extract(backup, sounds["sample"], dest))]
    return flags, env
