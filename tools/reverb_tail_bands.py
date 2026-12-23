#!/usr/bin/env python3
"""Per octave band decay of the LLE program reverb against the port (OQ21c, simulator part).

Reads `lle_golden --wav` renders of one note: `DIR/t8a0.wav`, `t8a38.wav`, `t8a127.wav` (Hall at
`kRvbAmt` 0, 38, 127) and `DIR/t<type>a127.wav` for every other `--types` entry. Takes the
harness's direct dry path out of them, runs the port through `reverb_lle_ab --out` on the same
bus, and prints one CSV row per type and band (`docs/research/reverb-tail-bands.md`). Derived
numbers only; the WAVs stay local.

    cargo build --release -p nord-tools --bin reverb_lle_ab
    uv run python tools/reverb_tail_bands.py DIR > docs/research/data/fx-reverb-tail-bands.csv
"""

from __future__ import annotations

import argparse
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
AB = ROOT / "target" / "release" / "reverb_lle_ab"
RATE = 43402.34
#: Octave bands in Hz; (0, 21700) is the broadband row.
BANDS = [(0, 21700), (31, 88), (88, 177), (177, 354), (354, 707), (707, 1414)]
BANDS += [(1414, 2828), (2828, 5657), (5657, 11314)]
#: The note is released at about 7.6 s of the 300,000 tick render; the fit starts after it.
FIT_FROM_S = 8.2
#: Early and late one second windows of the level columns.
LEVEL_AT_S = (8.2, 11.0)
WINDOW_S = 0.5
FIT_SPAN_DB = 45.0
FLOOR_DB = -140.0


def send(ui: float) -> float:
    """The `kRvbAmt` send word (`fx/fw_map.rs` `reverb_send`)."""
    x = ui / 128.0
    return 1.0 if ui >= 127 else x * x * (2.0 - x)


def dry(ui: float) -> float:
    """The `kRvbAmt` dry word (`reverb_dry`)."""
    return (1.0 - send(ui) ** 2) ** 0.5


def direct_path(a0: np.ndarray, a38: np.ndarray, a127: np.ndarray) -> np.ndarray:
    """The part of the renders that does not pass the reverb (`reverb-wet-level-lle.md` s3)."""
    g, w = dry(38), send(38)
    return (a38 - g * a0 - w * a127) / (1.0 - g - w)


def read_wav(path: Path) -> np.ndarray:
    """Stereo float32 WAV as an `(n, 2)` array."""
    b = path.read_bytes()
    i = 12
    while i < len(b):
        n = int.from_bytes(b[i + 4 : i + 8], "little")
        if b[i : i + 4] == b"data":
            return np.frombuffer(b[i + 8 : i + 8 + n], "<f4").astype(np.float64).reshape(-1, 2)
        i += 8 + n + (n & 1)
    raise ValueError(f"{path}: no data chunk")


def write_wav(path: Path, x: np.ndarray, like: Path) -> None:
    """Writes `x` with the header of `like`, the same format."""
    head = like.read_bytes()
    data = x.astype("<f4").tobytes()
    path.write_bytes(head[: head.index(b"data")] + b"data" + struct.pack("<I", len(data)) + data)


def band(x: np.ndarray, lo: float, hi: float) -> np.ndarray:
    """`x` with the FFT bins outside `lo..hi` Hz zeroed."""
    spec = np.fft.rfft(x, axis=0)
    f = np.fft.rfftfreq(len(x), 1.0 / RATE)
    spec[(f < lo) | (f >= hi)] = 0
    return np.fft.irfft(spec, len(x), axis=0)


def level_db(x: np.ndarray, t0: float, width: float) -> float:
    s = x[int(t0 * RATE) : int((t0 + width) * RATE)]
    m = float(np.mean(s * s)) if len(s) else 0.0
    return 10.0 * np.log10(m) if m > 0 else -999.0


def t60(x: np.ndarray, t0: float, t1: float) -> float | None:
    """Line fit of the window levels from `t0` until they fall `FIT_SPAN_DB`; `None` if unfit."""
    points: list[tuple[float, float]] = []
    t = t0
    while t + WINDOW_S <= t1:
        d = level_db(x, t, WINDOW_S)
        if d > FLOOR_DB:
            if points and d < points[0][1] - FIT_SPAN_DB:
                break
            points.append((t + WINDOW_S / 2, d))
        t += WINDOW_S
    if len(points) < 3:
        return None
    slope = np.polyfit(*np.array(points).T, 1)[0]
    return float(-60.0 / slope) if slope < 0 else None


def rows(typ: int, lle: np.ndarray, port: np.ndarray) -> list[str]:
    """CSV rows of one type: band centre, T60 LLE / port, level and difference early and late."""
    n = min(len(lle), len(port))
    lle, port = lle[:n], port[:n]
    end = n / RATE - 0.05
    out = []
    for lo, hi in BANDS:
        x, y = (lle, port) if lo == 0 else (band(lle, lo, hi), band(port, lo, hi))
        name = "broad" if lo == 0 else str(int((lo * hi) ** 0.5))
        cols = [f"{t60(x, FIT_FROM_S, end) or 0:.2f}", f"{t60(y, FIT_FROM_S, end) or 0:.2f}"]
        for at in LEVEL_AT_S:
            a, b = level_db(x, at, 1.0), level_db(y, at, 1.0)
            cols += [f"{a:.1f}", f"{b - a:+.1f}"]
        out.append(",".join([str(typ), name, *cols]))
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("dir", type=Path)
    ap.add_argument("--types", default="8,9,10,11")
    ns = ap.parse_args(argv)
    ref = ns.dir / "t8a0.wav"
    a0, a38, a127 = (read_wav(ns.dir / f"t8a{v}.wav") for v in (0, 38, 127))
    d = direct_path(a0, a38, a127)
    print(
        "type,band_hz,lle_t60_s,port_t60_s,lle_db_8_7s,port_minus_lle_db_8_7s,"
        "lle_db_11_5s,port_minus_lle_db_11_5s"
    )
    with tempfile.TemporaryDirectory() as tmp:
        t = Path(tmp)
        write_wav(t / "bus.wav", a0 - d, ref)
        for typ in (int(v) for v in ns.types.split(",")):
            wet = read_wav(ns.dir / f"t{typ}a127.wav") - d
            write_wav(t / "wet.wav", wet, ref)
            cmd = [str(AB), "--dry", str(t / "bus.wav"), "--wet", str(t / "wet.wav")]
            cmd += ["--type", str(typ), "--amount", "127", "--release-s", "7.6", "--ring-words"]
            cmd += ["--out", str(t / "port.wav")]
            subprocess.run(cmd, check=True, capture_output=True)
            print("\n".join(rows(typ, wet, read_wav(t / "port.wav"))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
