#!/usr/bin/env python3
"""The FX bus of an `lle_golden` run: what follows the delay, and the gain from a bus to the host.

`links` reads the `--wav` post files of a run with `NS4_LLE_BOOT_POOLS=1` (the ARM links the
stages) and prints every delay record with the record after it and their input buffers. `gain`
reads an `NS4_LLE_DM_TRACE=fx1:C0458:64` file and the host wav, and prints the peak of each FX1
bus buffer and the host peak over the loudest one.

`scale` compares the final outputs of one program and note: the LLE host peak over `0.1866` (the
master word, which is the whole gain after the bus only at layer fader 1) over the native render's
peak. The native figure is after the layer fader, the bus
gain and the master, so it is **not** the scale at the native delay input.

    python tools/lle_fx_bus.py scale WAV/pno-key_6000.wav native.wav
    python tools/lle_fx_bus.py links WAV/pno-key_1500
    python tools/lle_fx_bus.py gain TRACE WAV/pno-key_6000.wav

Method and results: `docs/research/fx-delay-bus-and-colour.md`. Numbers and addresses only.
"""

from __future__ import annotations

import argparse
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_stage_order as order  # noqa: E402

#: first word of the first FX1 bus buffer and words per buffer (four stereo frames)
BUS_BASE, BUS_WORDS = 0xC0458, 8


def delay_links(words: dict[int, int]) -> list[tuple[int, int, int, int]]:
    """`(delay routine, its input, next routine, its input)` for every delay record with a next."""
    fns = {a: v for a, v in words.items() if a in order.STAGES and v in order.CODE}
    out = []
    for at, fn in sorted(fns.items()):
        after = words.get(at + 3, 0) - order.DISPATCH
        if order.NAMES.get(fn) == "DELAY" and after in fns:
            out.append((fn, words.get(at + 1, 0), fns[after], words.get(after + 1, 0)))
    return out


def bus_peaks(trace: str) -> dict[int, float]:
    """Peak magnitude of each bus buffer over the ticks of a `TICK dm CHIP 0xBASE: words` trace."""
    peaks: dict[int, float] = {}
    for line in trace.splitlines():
        part = line.split()
        if len(part) < 5 or part[1] != "dm":
            continue
        base = int(part[3].rstrip(":"), 16)
        for i, word in enumerate(part[4:]):
            value = abs(struct.unpack(">f", bytes.fromhex(word))[0])
            if math.isfinite(value):
                key = base + i - (base + i - BUS_BASE) % BUS_WORDS
                peaks[key] = max(peaks.get(key, 0.0), value)
    return peaks


def float_wav_peak(data: bytes) -> float:
    """Peak magnitude of a 32 bit float WAV."""
    if data[:4] != b"RIFF" or struct.unpack("<H", data[20:22])[0] != 3:
        raise ValueError("not a float WAV")
    body = data[data.index(b"data") + 8 :]
    return max((abs(v) for (v,) in struct.iter_unpack("<f", body[: len(body) // 4 * 4])), default=0)


#: VERIFIED master word `0x3E3F1412` = `DM(0xB651A)` (`piano-bus-scale-end-to-end.md`, checked by
#: `tools/arm_master_level.py`). The layer fader `(v / 127)^2` also sits after the bus
#: (`fx1-stage-gains.md`): this word alone is the gain only at fader 1.
MASTER = struct.unpack(">f", bytes.fromhex("3E3F1412"))[0]


def bus_over_output(host_peak: float, native_peak: float) -> float:
    """LLE bus level over the native **final output** for the same program and note."""
    if not native_peak:
        raise ValueError("the native render is silent")
    return host_peak / (MASTER * native_peak)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    links = sub.add_parser("links")
    links.add_argument("prefix", help="DIR/pno-key_<ticks>")
    gain = sub.add_parser("gain")
    gain.add_argument("trace", type=Path)
    gain.add_argument("wav", type=Path)
    scale = sub.add_parser("scale")
    scale.add_argument("host", type=Path)
    scale.add_argument("native", type=Path)
    args = ap.parse_args(argv)
    if args.command == "scale":
        host, native = (float_wav_peak(p.read_bytes()) for p in (args.host, args.native))
        ratio = bus_over_output(host, native)
        print(f"host {host:.6f} native {native:.4f} bus/final-output {ratio:.4f}")
        return 0
    if args.command == "links":
        for core in (1, 2):
            path = Path(f"{args.prefix}_fx{core}_posts.txt")
            if not path.exists():
                continue
            for fn, src, nxt, dst in delay_links(order.posted_words(path.read_text())):
                print(f"fx{core} delay {fn:#x} in {src:#x} -> {nxt:#x} in {dst:#x}")
        return 0
    peaks = bus_peaks(args.trace.read_text())
    host = float_wav_peak(args.wav.read_bytes())
    for base, peak in sorted(peaks.items()):
        if peak:
            print(f"bus {base:#x}: peak {peak:.5f}")
    print(f"host peak {host:.6f}, host / loudest bus {host / max(peaks.values()):.4f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
