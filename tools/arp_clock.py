#!/usr/bin/env python3
"""Bound the board's audio clock with the arpeggiator step of a hardware recording.

    python tools/arp_clock.py docs/research/data/arp-video-onsets.json --tempo 100

Under MST CLK the arpeggiator follows the Master Clock word of PNO core 1, which adds
`tempo_word >> 8` per DSP pass (docs/research/pump-clock-writer.md s1, VERIFIED). The step of a
recorded arpeggio therefore measures the pass rate, not the ARM timer. This tool compares the step
of `tools/arp_video_onsets.py` output (numbers only) with the step predicted at the firmware's
frame rate `F` (docs/research/audio-clock.md s9).
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import dataclass
from pathlib import Path

import audio_clock

#: Frames of one DSP pass of PNO core 1 (EMPIRICAL, docs/research/pno-full-pass.md s1).
FRAMES_PER_PASS = 2
#: Position units of one beat after the ARM's `>> 8` (VERIFIED, pump-clock-writer.md s1).
UNITS_PER_BEAT = 1 << 19


def frame_rate_hz() -> float:
    """`F`, the frame rate the firmware was written for (VERIFIED, audio-clock.md s1)."""
    return audio_clock.ARM_MASTER_HZ / 1024


def tempo_word(bpm: float) -> int:
    """`DM(0xB016E)`, the ARM's tempo word `round(bpm * 2^40 / (960 F))`.

    VERIFIED against docs/research/data/pump-clock-arm-words.csv (five tempos).
    """
    return round(bpm * 2**40 / (960 * frame_rate_hz()))


def arp_step_ms(bpm: float, beats: float = 0.25) -> float:
    """Duration of an arpeggiator step of `beats` (default 1/16) when the passes run at `F / 2`."""
    passes = beats * UNITS_PER_BEAT * 256 / (tempo_word(bpm) >> 8)
    return 1000.0 * passes / (frame_rate_hz() / FRAMES_PER_PASS)


def measured_steps_ms(report: dict, nominal_ms: float) -> list[float]:
    """One step estimate per window: its longest autocorrelation lag divided by the step count.

    The longest lag has the smallest relative error of the peak refinement.
    """
    out = []
    for window in report["windows"]:
        lag = max(ms for ms, _ in window["peaks"])
        steps = round(lag / nominal_ms)
        if steps < 1:
            raise ValueError(f"no lag of at least one step in window from {window['from_s']} s")
        out.append(lag / steps)
    return out


@dataclass(frozen=True)
class ArpCheck:
    """Predicted against recorded step."""

    predicted_ms: float
    measured_ms: float
    #: Board audio clock against `F` (positive: the board runs fast).
    ppm: float
    #: Half the spread of the window estimates, in ppm.
    spread_ppm: float


def arp_check(report: dict, bpm: float) -> ArpCheck:
    predicted = arp_step_ms(bpm)
    steps = measured_steps_ms(report, predicted)
    mean = sum(steps) / len(steps)
    return ArpCheck(
        predicted_ms=predicted,
        measured_ms=mean,
        ppm=(predicted / mean - 1.0) * 1e6,
        spread_ppm=(max(steps) - min(steps)) / 2.0 / mean * 1e6,
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("onsets")
    ap.add_argument("--tempo", type=float, required=True)
    args = ap.parse_args(argv)
    c = arp_check(json.loads(Path(args.onsets).read_text()), args.tempo)
    print(f"step at F            {c.predicted_ms:.4f} ms (tempo {args.tempo:g}, 1/16)")
    print(f"step in recording    {c.measured_ms:.4f} ms")
    print(f"audio clock vs F     {c.ppm:+.0f} ppm, window half spread {c.spread_ppm:.0f} ppm")
    return 0


if __name__ == "__main__":
    sys.exit(main())
