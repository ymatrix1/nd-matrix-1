#!/usr/bin/env python3
"""The organ SUSTPED bit on the LLE: when the key-off words reach the organ DSP.

Patches the layer A bit of one `.ns4p` off and on, puts each into the EEPROM of its own LLE world
and runs `lle_engine_run` with: key 60 down, sustain pedal down, key up, pedal up. It counts the
PNO core 1 messages per window of the message log. With the bit clear the key-off burst is in the
key up window, with the bit set in the pedal up window. Exit code 0 when both are so. Only counts
are printed, never message words.

    uv run --with unicorn --with capstone python tools/lle_organ_sustped.py \\
        --lle-dir target/lle/img --eeprom target/oled/eeprom.bin \\
        --work target/lle/organ-sustped "B3 70s Rock.ns4p"

`--lle-dir` holds the chip images of `docs/research/a52-end-to-end.md` (`arm/`, `PNO/`, ...),
`--eeprom` the image of `arm_store.py store`, and `--bin` the release `lle_engine_run`.
Result: `docs/research/organ-sustped.md`.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from collections.abc import Iterable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arm_organ_sustped as aos

#: Engine ticks of the script (24,000 are one second).
NOTE_ON, PEDAL_DOWN, KEY_UP, PEDAL_UP, END = 1500, 3000, 5000, 9000, 12000
#: Pass window of the key up and of the pedal up in the message log, and the burst that marks a
#: key-off (the idle windows hold under 20 messages).
KEY_UP_PASSES = range(4000, 6000)
PEDAL_UP_PASSES = range(7500, 9500)
BURST = 50


def passes(lines: Iterable[str]) -> list[int]:
    """The pass number of each `--msg pass:word=value` line."""
    return [int(line.split()[1].split(":", 1)[0]) for line in lines if line.startswith("--msg ")]


def largest_burst(at: list[int], window: range, width: int = 500) -> int:
    """Most messages in any `width` passes of `window`."""
    return max(sum(start <= p < start + width for p in at) for start in window[::width])


def verdict(bit: int, key_up: int, pedal_up: int) -> bool:
    """The key-off burst is at the pedal up with the bit set, at the key up without it."""
    early, late = key_up >= BURST, pedal_up >= BURST
    return (late and not early) if bit else (early and not late)


def command(exe: Path, world: Path, msgs: Path) -> list[str]:
    """The `lle_engine_run` call of one world."""
    return [
        str(exe), "--dir", str(world), "--runs", "1", "--ticks", str(END),
        "--note-on", f"{NOTE_ON}:60:100", "--cc", f"{PEDAL_DOWN}:64:127",
        "--note-off", f"{KEY_UP}:60", "--cc", f"{PEDAL_UP}:64:0",
        "--dump-msgs", str(msgs),
    ]  # fmt: skip


def build_world(world: Path, lle_dir: Path) -> None:
    """A world that links the DSP images of `lle_dir` and owns its `arm/` directory."""
    (world / "arm").mkdir(parents=True, exist_ok=True)
    for source in sorted(lle_dir.iterdir()):
        if source.name == "arm":
            for image in source.glob("bank0_*.bin"):
                shutil.copy(image, world / "arm" / image.name)
        elif not (world / source.name).exists():
            (world / source.name).symlink_to(source.resolve(), target_is_directory=True)


def run(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    failed = False
    for bit in (0, 1):
        world = ns.work / f"w{bit}"
        build_world(world, ns.lle_dir)
        program = ns.work / f"s{bit}.ns4p"
        program.write_bytes(aos.patch(ns.program.read_bytes(), (bit, 0)))
        tool = Path(__file__).resolve().parent / "make_program_eeprom.py"
        subprocess.run(
            [
                sys.executable,
                str(tool),
                str(ns.eeprom),
                str(program),
                str(world / "arm/eeprom.bin"),
            ],
            check=True,
            capture_output=True,
        )
        msgs = ns.work / f"m{bit}"
        subprocess.run(command(ns.bin, world, msgs), check=True, capture_output=True)
        at = passes((msgs / "pno1.msgs").read_text().splitlines())
        key_up = largest_burst(at, KEY_UP_PASSES)
        pedal_up = largest_burst(at, PEDAL_UP_PASSES)
        good = verdict(bit, key_up, pedal_up)
        failed |= not good
        print(
            f"bit {bit}: key up {key_up}, pedal up {pedal_up} messages {'ok' if good else 'FAIL'}"
        )
    return int(failed)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("program", type=Path)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--bin", type=Path, default=Path("target/release/lle_engine_run"))
    return run(ap.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
