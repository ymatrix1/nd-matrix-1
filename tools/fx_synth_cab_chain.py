#!/usr/bin/env python3
"""The synth amp cabinet measured through the FX chain the ARM installs (end to end level).

`fx_synth_cabinet.py` verifies the routine alone. This runs FX core 1 with every word a recalled
program posts (`fx_stage_order.py --script` of an `lle_golden` run with `NS4_LLE_BOOT_POOLS=1`), a
sine on the synth layer A input, the FIR0 accelerator, and taps the synth A bus after the pass,
three times: as installed, with the cabinet slot on the null stub, and with drive and cabinet on
it. `installed - no cabinet` is what the cabinet adds through the whole chain; it is compared with
the response computed from the same words.

    python tools/fx_synth_cab_chain.py FX/core1_sram.bin fx1.script --work DIR

Core 2 kicks the accelerator on the chip (`CTL1 = 0x117`, both cores' chains); here core 1's six
channels are kicked in the same pass of eight and the chain loops on core 1 (as
`fx_synth_cabinet.py verify` does). Method and results: `docs/research/fx-synth-cabinet.md` s6.
"""

from __future__ import annotations

import argparse
import math
import struct
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_synth_cabinet as cab  # noqa: E402

#: VERIFIED: the synth A amp unit's routine slots (`DM 0xC1A9E + 4` drive, `+ 5` cabinet) and the
#: null stub the ARM installs for a stage that is off (core 1)
DRIVE_SLOT, CAB_SLOT, NULL_STUB = 0xC1AA2, 0xC1AA3, 0x1231CB
#: VERIFIED: synth layer A bus of FX core 1 (`fx1-stage-gains.md`)
BUS = 0xC0458
#: synth units run at twice the DSP frame rate (4 frames a pass)
RATE = int(2 * cab.FRAME_RATE)
VARIANTS = {"installed": (), "no_cabinet": (CAB_SLOT,), "no_amp": (DRIVE_SLOT, CAB_SLOT)}


def build_script(flat: str, stubbed: tuple[int, ...], passes: int) -> str:
    """The flat script, the given slots on the null stub, the chain link back to its head and one
    accelerator kick every eighth pass, in pass order."""
    lines = [ln for ln in flat.split("\n") if ln]
    lines += [f"0 {a:#x} {NULL_STUB:#010x}" for a in stubbed]
    lines.append(f"0 {cab.CHAIN_LINK:#x} {cab.CHAIN_HEAD:#010x}")
    lines += [f"{p} {cab.CTL1:#x} {cab.KICK:#010x}" for p in range(1, passes, 8)]
    return "\n".join(sorted(lines, key=lambda ln: int(ln.split()[0]))) + "\n"


def left_of(wav: bytes) -> list[float]:
    """Left channel of a float stereo WAV."""
    at = wav.index(b"data")
    n = struct.unpack("<I", wav[at + 4 : at + 8])[0]
    return list(struct.unpack(f"<{n // 4}f", wav[at + 8 : at + 8 + n]))[0::2]


def rms_db(x: list[float]) -> float:
    return 10 * math.log10(sum(v * v for v in x) / len(x) + 1e-30)


def words_of(flat: str) -> dict[int, int]:
    return {int(p[1], 16): int(p[2], 16) for p in (ln.split() for ln in flat.split("\n") if ln)}


def computed_db(words: dict[int, int], hz: float) -> float:
    """The cabinet's response at `hz` from its words (`fx_synth_cabinet.model`)."""
    impulse = [1.0] + [0.0] * 4095
    return 20 * math.log10(cab.magnitude(cab.model(cab.cabinet_of(words), impulse), hz, RATE))


def run(image: Path, script: Path, hz: float, wav: Path, binary: Path) -> float:  # pragma: no cover
    cmd = [str(binary), str(image), "--core", "1", "--passes", "5000", "--lead", "3000"]
    cmd += ["--script", str(script), "--fir-accel", "--sine", f"{hz}:0.05", "--rate", str(RATE)]
    cmd += ["--tap", f"{BUS:#x}", "--wav", str(wav)]
    subprocess.run(cmd, capture_output=True, text=True, check=True)
    return rms_db(left_of(Path(f"{wav}.tap.wav").read_bytes())[-4000:])


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("image", type=Path, help="FX core 1 SRAM image")
    ap.add_argument("script", type=Path, help="fx_stage_order.py --script of the program")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--hz", type=float, nargs="+", default=[250.0, 1000.0, 3000.0])
    ap.add_argument("--sharc-fxlive", type=Path, default=Path("target/release/sharc-fxlive"))
    a = ap.parse_args(argv)
    flat = a.script.read_text()
    a.work.mkdir(parents=True, exist_ok=True)
    print("Hz    installed-no_amp  cabinet through the chain  cabinet computed (dB)")
    for hz in a.hz:
        level = {}
        for name, stubbed in VARIANTS.items():
            script = a.work / f"{name}.script"
            script.write_text(build_script(flat, stubbed, 5000))
            level[name] = run(a.image, script, hz, a.work / f"{name}.wav", a.sharc_fxlive)
        print(
            f"{hz:5.0f} {level['installed'] - level['no_amp']:16.2f} "
            f"{level['installed'] - level['no_cabinet']:26.2f} "
            f"{computed_db(words_of(flat), hz):17.2f}"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
