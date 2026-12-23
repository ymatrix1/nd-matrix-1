#!/usr/bin/env python3
"""Osc Ctrl of a synth voice: knob, LFO and oscillator envelope, checked against the SHARC oracle.

    python tools/synth_osc_ctrl_law.py --image DIR/core2_sram.bin [--sharc-org PATH]

The ORG core 2 pass builds, per channel, the words the oscillator stages read:

    s5  = clip((w8 + o) + (w10 + p) lfo + w20 env, +-0.5) + 0.5      stages reading `DM(-5, I2)`
    s17 = clip(w8 + o, +-0.5) + 0.5                                  Shape triangle and square
    s19 = clip((w10 + p) lfo + w20 env, +-1)

`w8` / `w10` are the strip copies of common words 6 (`kOscCtrl`) and 8 (LFO depth), `o` / `p` second
offsets (0 here), `w20` the Env To Osc Ctrl flag, `lfo` the smoothed `wave + offset` of the LFO
(`DM(0xC1E34)`; the ARM writes offset 1 for the stages that read `s5` and 0 for Shape triangle and
square) and `env` the oscillator envelope chain (`DM(0xC1192)`), which already includes the
Env Amt of common word 12: with the `-1.0` the ARM writes to strip word 24, `a L` for an amount
`a >= 0` and `|a| (1 - L)` for `a < 0` (:func:`envelope_term`), times `G / 128` with Osc Env
velocity, where the ARM sends the amount to `0x182` instead.

The probe pokes the words the ARM writes, presses a key, and compares the
oracle words with :func:`control_words` fed the oracle's own `lfo` and `env`.

`docs/research/synth-osc-ctrl-law.md`. Only derived numbers appear; the image stays local.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import synth_adr_oracle as adr
import synth_cutoff_note_probe as probe

# VERIFIED (watch of the store sites, `docs/research/synth-osc-ctrl-law.md` s1): words of lane x of
# the voice frame and of the control sources.
S5, S17, LFO, ENV = 0xC1F91, 0xC1FA7, 0xC1E34, 0xC1192
LFO_OFFSET = 0xC13A9
# Message addresses relative to `0xE0000`: common block words 6, 8, 12 of layer A and
# strip 0 word 20.
MSG_KNOB, MSG_DEPTH, MSG_ENV_AMT, MSG_ENV_FLAG = 0x2EE, 0x2F0, 0x2F4, 20
MSG_OSC_ADR = (32, 33, 34)
# VERIFIED (ARM recall capture, `docs/research/synth-osc-ctrl-law.md` s1.1): strip word 24 is -1.0
# at every program recall, and the amount of an envelope with velocity goes to word 0x182.
MSG_ENV_REST, MSG_ENV_AMT_VEL = 24, 0x182
# Slow attack, held decay: the level is still rising at the last pass, so both signs are visible.
SLOW_ADR = (0x1A000000, 0x3F000000, 0x00000000)
# Fastest attack, held decay, fastest release of the oscillator envelope chain (ADR words).
FAST_ADR = (0xC0000000, 0x3F000000, 0x00000000)
KEY_PASS, PASSES, TOLERANCE = 1500, 3000, 1e-4

# `(knob, LFO depth word, envelope amount word, LFO offset word)`.
CASES = (
    (0, 0.0, 0.5, 0.0),
    (32, 0.0, -0.5, 0.0),
    (32, 0.0, 0.25, 0.0),
    (100, 0.0, 0.5, 0.0),
    (64, 0.25, 0.0, 1.0),
    (127, 0.5, 0.0, 1.0),
    (10, 100 / 127, 0.3, 1.0),
)


def clip(x: float, limit: float) -> float:
    return max(-limit, min(limit, x))


def control_words(
    knob: int, depth: float, env: float, lfo: float, flag: float = 1.0
) -> tuple[float, float, float]:
    """`(s5, s17, s19)` for the knob `0..127`, the depth word, the envelope chain level and the
    LFO value."""
    w8 = -0.5 + knob / 127.0
    mod = depth * lfo + flag * env
    return clip(w8 + mod, 0.5) + 0.5, clip(w8, 0.5) + 0.5, clip(mod, 1.0)


def bits(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def value(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0]


def envelope_term(amount: float, level: float, key_byte: int | None = None) -> float:
    """The envelope chain for the amount `-1..1` and the level `0..1`; `key_byte` `0..127` when Osc
    Env velocity is on (`G = key_byte`, 128 at 127)."""
    g = 1.0 if key_byte is None else (128 if key_byte >= 127 else key_byte) / 128
    return g * (amount * level + max(-amount, 0.0))


def messages(knob: int, depth: float, env_amt: float) -> list[tuple[int, int, int]]:
    """The `(pass, address, word)` messages of one case."""
    words = {
        MSG_KNOB: bits(-0.5 + knob / 127.0),
        MSG_DEPTH: bits(depth),
        MSG_ENV_AMT: bits(env_amt),
        MSG_ENV_FLAG: bits(1.0),
        MSG_ENV_REST: bits(-1.0),
    }
    words.update(zip(MSG_OSC_ADR, FAST_ADR, strict=True))
    return [(0, a, w) for a, w in words.items()]


def run_case(
    sharc_org: str, image: str, case: tuple[int, float, float, float]
) -> dict[str, float]:  # pragma: no cover - needs the local firmware image
    """Oracle words of one case at the last pass, key held since `KEY_PASS`."""
    knob, depth, env_amt, offset = case
    rows = adr.run_script(
        sharc_org,
        image,
        PASSES,
        msgs=messages(knob, depth, env_amt),
        pre={LFO_OFFSET: bits(offset)},
        pokes=[(KEY_PASS, adr.CONTROLLER, probe.voice_word(60))],
        bufs=[f"{S5:#x}:1:f32", f"{S17:#x}:4:f32", f"{LFO:#x}:1:f32", f"{ENV:#x}:1:f32"],
    )
    last = PASSES - 1
    return {
        "s5": value(rows[(last, 0)][0]),
        "s17": value(rows[(last, 1)][0]),
        "s19": value(rows[(last, 1)][2]),
        "lfo": value(rows[(last, 2)][0]),
        "env": value(rows[(last, 3)][0]),
    }


def key_word(key_byte: int | None) -> int:
    """The ARM's note-on word of middle C: byte 1 is `0x80 + g` (`keydown-zones.md` s7), here
    `g = key_byte`, or 127 for a run without velocity."""
    return probe.voice_word(60, 0x80 + (127 if key_byte is None else key_byte))


def envelope_messages(amount: float, velocity: bool) -> list[tuple[int, int, int]]:
    """Messages of one envelope-chain run with the slow attack."""
    msgs = [m for m in messages(64, 0.0, 0.0 if velocity else amount) if m[1] not in MSG_OSC_ADR]
    msgs += [(0, a, w) for a, w in zip(MSG_OSC_ADR, SLOW_ADR, strict=True)]
    if velocity:
        msgs.append((0, MSG_ENV_AMT_VEL, bits(amount)))
    return msgs


def run_envelope(
    sharc_org: str, image: str, amount: float, key_byte: int | None
) -> float:  # pragma: no cover - needs the local firmware image
    """The envelope chain at the last pass, key held since `KEY_PASS`."""
    rows = adr.run_script(
        sharc_org,
        image,
        PASSES,
        msgs=envelope_messages(amount, key_byte is not None),
        pokes=[(KEY_PASS, adr.CONTROLLER, key_word(key_byte))],
        bufs=[f"{ENV:#x}:1:f32"],
    )
    return value(rows[(PASSES - 1, 0)][0])


def envelope_errors(
    sharc_org: str, image: str
) -> list[float]:  # pragma: no cover - needs the local firmware image
    """Errors of both signs against the law, with the level read from the `+amount` run."""
    out = []
    for amount in (0.5, 0.15):
        level = run_envelope(sharc_org, image, amount, None) / amount
        for signed, key_byte in ((-amount, None), (amount, 64), (-amount, 64), (-amount, 127)):
            got = run_envelope(sharc_org, image, signed, key_byte)
            want = envelope_term(signed, level, key_byte)
            out.append(abs(got - want))
            case = f"amount {signed:+.2f} key byte {key_byte} level {level:.5f}"
            print(f"{case}: {got:.5f} err={out[-1]:.2e}")
    return out


def errors(case: tuple[int, float, float, float], got: dict[str, float]) -> list[float]:
    """Absolute errors of `s5`, `s17`, `s19` against the law."""
    knob, depth, _, _ = case
    want = control_words(knob, depth, got["env"], got["lfo"])
    return [abs(got[k] - w) for k, w in zip(("s5", "s17", "s19"), want, strict=True)]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--image", required=True)
    ap.add_argument("--sharc-org", default="target/release/sharc-org")
    ns = ap.parse_args(argv)
    worst = 0.0
    for case in CASES:
        got = run_case(ns.sharc_org, ns.image, case)
        err = max(errors(case, got))
        worst = max(worst, err)
        print(case, " ".join(f"{k}={v:.5f}" for k, v in got.items()), f"err={err:.2e}")
    worst = max([worst, *envelope_errors(ns.sharc_org, ns.image)])
    print(f"worst error {worst:.2e}")
    return 0 if worst <= TOLERANCE else 1


if __name__ == "__main__":
    sys.exit(main())
