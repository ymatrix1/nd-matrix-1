#!/usr/bin/env python3
"""Check the synth and organ delay loop lag on the full LLE (`lle_golden`, D1522).

Two independent checks against the running ARM-booted LLE at the firmware FX pass rate
(`NS4_LLE_FX_FW_RATE=1`):

1. ``organ`` (``Vintage Vox J3``, ``pno1:0xC2F5A``, routine ``0x1208D9``, one block per call at
   ``F = 43,402.34 Hz``): configures straight feedback (0.8), identity all-passes
   (``a1 = a2 = 1.0``), no shaper, and fixed taps (40 and 80 frames). Injects a single-frame
   impulse into the send buffer ``0xC011A`` and tracks the ring write pointer ``c[0x1B]``
   (``0xB28B5``). Measures ``first_echo - write_frame`` and ``repeat_k - repeat_{k-1}``; the
   difference is the extra feedback loop lag in organ frames (expected: 2).

2. ``synth`` (``B3 Jazz Split``, ``fx1:0xB63FE``, routine ``0x1208AF``, two blocks per call at
   ``2F = 86,804.69 Hz``): configures straight feedback (1.0) and injects a single-call packed tap
   into FX core 1's PRU0 receive buffers (``0xC0270`` / ``0xB00F0``). Verifies that the tap
   appears in block 0 of the delay output ``0xC0458`` and in block 1 of the send buffer ``0xC0480``
   (1 block = 2 synth frames later).

Usage:
    uv run python tools/lle_delay_loop_lag.py organ --dir DIR --exe lle_golden --out OUT
    uv run python tools/lle_delay_loop_lag.py synth --dir DIR --exe lle_golden --out OUT

``DIR`` is an LLE world directory with ``arm/eeprom-organ.bin`` set to ``Vintage Vox J3`` (organ)
or ``B3 Jazz Split`` (synth), plus ``boot_log.jsonl`` and the DSP images. Build the EEPROM with
``tools/make_program_eeprom.py - <program.ns4p> DIR/arm/eeprom-organ.bin``. Prints derived numbers
only (D20, D128).
"""

from __future__ import annotations

import argparse
import os
import struct
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fx_pe import fpack  # noqa: E402

#: base environment for ARM-booted firmware FX pass rate in `lle_golden`
LLE_ENV = {
    "NS4_LLE_BOOT_POOLS": "1",
    "NS4_LLE_FIR_ACCEL": "1",
    "NS4_LLE_FX_FW_RATE": "1",
    "NS4_LLE_CORE_ALIAS": "pno1:pno2",
    "NS4_LLE_STRIP_TX": "pno2:c0000:fx1:2",
}

ORGAN_CTX = 0xB289A
ORGAN_WR_PTR = ORGAN_CTX + 0x1B
ORGAN_RING_BASE = 0x0800_C000
ORGAN_SEND = 0xC011A

SYNTH_CTX = 0xC1D0A
SYNTH_OUT = 0xC0458
SYNTH_SEND = 0xC0480
SYNTH_RX_BUFFERS = (0xC0270, 0xB00F0)
SYNTH_TAP_WORDS = 16
SYNTH_WEIGHT_WORDS = range(16, 19)

#: one stereo block is 2 frames x 2 channels = 4 words
BLOCK_WORDS = 4


def f2h(x: float) -> str:
    return struct.pack(">f", x).hex()


def h2f(h: str) -> float:
    return struct.unpack(">f", bytes.fromhex(h))[0]


def parse_trace(text: str) -> dict[int, dict[str, list[str]]]:
    """Group ``TICK dm CHIP 0xADDR: w0 w1 ...`` lines by tick and address."""
    by_tick: dict[int, dict[str, list[str]]] = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) < 5 or parts[1] != "dm":
            continue
        tick = int(parts[0])
        addr = parts[3].rstrip(":").lower()
        by_tick.setdefault(tick, {})[addr] = parts[4:]
    return by_tick


def organ_echo_frames(
    trace_text: str,
    threshold: float = 0.001,
    wr_addr: str = f"{ORGAN_WR_PTR:#x}",
    send_addr: str = f"{ORGAN_SEND:#x}",
) -> list[tuple[int, int, float]]:
    """Return ``(call_index, frame_pos, value)`` for each non-zero send L frame in order.

    Deduplicates ticks where ``pno1`` did not step (ring write pointer unchanged).
    """
    by_tick = parse_trace(trace_text)
    prev_ptr: int | None = None
    hits: list[tuple[int, int, float]] = []
    call_idx = -1
    for tick in sorted(by_tick):
        row = by_tick[tick]
        if wr_addr not in row or send_addr not in row:
            continue
        ptr = int(row[wr_addr][0], 16)
        if ptr == prev_ptr:
            continue
        prev_ptr = ptr
        call_idx += 1
        base = ptr - ORGAN_RING_BASE - 2
        snd = [h2f(w) for w in row[send_addr]]
        for frame_in_block, val in ((0, snd[0]), (1, snd[2])):
            if abs(val) > threshold:
                hits.append((call_idx, base + frame_in_block, val))
    return hits


def organ_loop_lag(write_frame: int, echo_frames: list[int]) -> dict[str, float | list[int]]:
    """Compute first echo gap, repeat gaps, and extra loop lag in organ frames."""
    if len(echo_frames) < 2:
        raise ValueError(f"need at least two echoes, got {echo_frames}")
    first_gap = echo_frames[0] - write_frame
    repeat_gaps = [b - a for a, b in zip(echo_frames, echo_frames[1:], strict=False)]
    extra = [g - first_gap for g in repeat_gaps]
    return {
        "first_gap": first_gap,
        "repeat_gaps": repeat_gaps,
        "extra_frames": extra,
    }


def organ_write_frame(
    trace_text: str, impulse_tick: int, wr_addr: str = f"{ORGAN_WR_PTR:#x}"
) -> int:
    """Ring frame index written on ``impulse_tick`` (the frame at ``impulse_tick - 1``)."""
    by_tick = parse_trace(trace_text)
    return int(by_tick[impulse_tick - 1][wr_addr][0], 16) - ORGAN_RING_BASE


def synth_send_lag_blocks(
    trace_text: str,
    threshold: float = 0.0001,
    out_addr: str = f"{SYNTH_OUT:#x}",
    send_addr: str = f"{SYNTH_SEND:#x}",
) -> int | None:
    """Blocks between the first sounding block of ``out_addr`` and ``send_addr``.

    Returns ``1`` when block 0 of output carries the tap and block 1 of sends carries it on the
    same call (2 synth frames at ``2F``).
    """
    by_tick = parse_trace(trace_text)
    for tick in sorted(by_tick):
        row = by_tick[tick]
        if out_addr not in row or send_addr not in row:
            continue
        out_v = [h2f(w) for w in row[out_addr]]
        snd_v = [h2f(w) for w in row[send_addr]]
        out_blocks = [
            b
            for b in range(2)
            if max(abs(v) for v in out_v[b * BLOCK_WORDS : (b + 1) * BLOCK_WORDS]) > threshold
        ]
        snd_blocks = [
            b
            for b in range(2)
            if max(abs(v) for v in snd_v[b * BLOCK_WORDS : (b + 1) * BLOCK_WORDS]) > threshold
        ]
        if out_blocks and snd_blocks:
            return snd_blocks[0] - out_blocks[0]
    return None


def organ_pokes(tap_frames: float, setup_tick: int = 250, impulse_tick: int = 300) -> list[str]:
    """`NS4_LLE_DM_POKE` entries for the organ delay impulse probe."""
    ctx = ORGAN_CTX
    pokes = [
        f"pno1:{ctx + 0x15:X}:{f2h(tap_frames)}:{setup_tick}",
        f"pno1:{ctx + 0x16:X}:{f2h(tap_frames)}:{setup_tick}",
        f"pno1:{ctx + 0x19:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x1B:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx - 0x14:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx - 0x1A:X}:{f2h(0.8)}:{setup_tick}",
        f"pno1:{ctx - 0x19:X}:{f2h(0.8)}:{setup_tick}",
        f"pno1:{ctx - 0x12:X}:{f2h(0.8)}:{setup_tick}",
        f"pno1:{ctx - 0x11:X}:{f2h(0.8)}:{setup_tick}",
        f"pno1:{ctx - 0x18:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x17:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x16:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x15:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x10:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x0F:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x0E:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x0D:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x0B:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx - 0x07:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx - 0x0A:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx - 0x06:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx + 0x00:X}:{f2h(1.0)}:{setup_tick}",
        f"pno1:{ctx + 0x01:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx + 0x02:X}:{f2h(0.0)}:{setup_tick}",
        f"pno1:{ctx - 0x1C:X}:00000000:{setup_tick}",
        f"pno1:{ctx - 0x1D:X}:00000000:{setup_tick}",
        f"pno1:{ctx - 0x1E:X}:00000000:{setup_tick}",
        f"pno1:{ORGAN_SEND:X}:{f2h(0.5)}:{impulse_tick}",
    ]
    return pokes


def synth_pokes(setup_tick: int = 400, impulse_tick: int = 500) -> list[str]:
    """`NS4_LLE_DM_POKE` entries for the synth delay single-call tap probe."""
    ctx = SYNTH_CTX
    p16 = fpack(struct.unpack(">I", struct.pack(">f", 0.25))[0])
    packed_lr = f"{(p16 | (p16 << 16)):08x}"
    w_one = f2h(1.0)
    pokes = [
        f"fx1:{ctx - 0x1B:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x14:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x1A:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x19:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x12:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x11:X}:{f2h(1.0)}:{setup_tick}",
        f"fx1:{ctx - 0x18:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x17:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x16:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x15:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x10:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x0F:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x0E:X}:{f2h(0.0)}:{setup_tick}",
        f"fx1:{ctx - 0x0D:X}:{f2h(0.0)}:{setup_tick}",
    ]
    for buf in SYNTH_RX_BUFFERS:
        for off in range(SYNTH_TAP_WORDS):
            pokes.append(f"fx1:{buf + off:X}:{packed_lr}:{impulse_tick}")
            pokes.append(f"fx1:{buf + off:X}:00000000:{impulse_tick + 1}")
        for off in SYNTH_WEIGHT_WORDS:
            pokes.append(f"fx1:{buf + off:X}:{w_one}:{impulse_tick}")
    return pokes


def run_lle(
    exe: Path, world: Path, out: Path, ticks: int, pokes: list[str], trace_spec: str
) -> str:
    out.mkdir(parents=True, exist_ok=True)
    trace_file = out / "trace.txt"
    env = (
        os.environ
        | LLE_ENV
        | {
            "NS4_LLE_DM_POKE": ",".join(pokes),
            "NS4_LLE_DM_TRACE": trace_spec,
            "NS4_LLE_DM_TRACE_FILE": str(trace_file),
        }
    )
    cmd = [
        str(exe),
        "--dir",
        str(world),
        "--scenario",
        "pno-key",
        "--ticks",
        str(ticks),
        "--write",
        "--pins",
        str(out / "pins"),
        "--wav",
        str(out),
    ]
    done = subprocess.run(cmd, env=env, capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(done.stderr[-2000:])
    return trace_file.read_text()


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local images
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("unit", choices=("organ", "synth"))
    ap.add_argument("--dir", type=Path, required=True, help="LLE world directory")
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_golden"))
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--taps", type=float, nargs="+", default=[40.0, 80.0])
    args = ap.parse_args(argv)

    if args.unit == "organ":
        ok = True
        for tap in args.taps:
            ticks = max(700, 400 + int(tap) * 6)
            text = run_lle(
                args.exe,
                args.dir,
                args.out / f"organ_{int(tap)}",
                ticks,
                organ_pokes(tap),
                f"pno1:{ORGAN_WR_PTR:X}:1,pno1:{ORGAN_SEND:X}:4",
            )
            wr0 = organ_write_frame(text, 300)
            hits = organ_echo_frames(text)
            stats = organ_loop_lag(wr0, [h[1] for h in hits])
            extra = stats["extra_frames"]
            ok &= all(e == 2 for e in extra)
            print(
                f"organ tap={tap:.0f}: wr0={wr0}, first_gap={stats['first_gap']}, "
                f"repeat_gaps={stats['repeat_gaps']}, extra_frames={extra}"
            )
        return 0 if ok else 1

    text = run_lle(
        args.exe,
        args.dir,
        args.out / "synth",
        520,
        synth_pokes(),
        f"fx1:{SYNTH_OUT:X}:8,fx1:{SYNTH_SEND:X}:8",
    )
    lag = synth_send_lag_blocks(text)
    print(f"synth: send lag = {lag} block(s) ({lag * 2 if lag is not None else '?'} frames at 2F)")
    return 0 if lag == 1 else 1


if __name__ == "__main__":
    raise SystemExit(main())
