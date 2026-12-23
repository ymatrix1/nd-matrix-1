#!/usr/bin/env python3
"""The record words a SAMPLE note sends for its start and loop, asked of the LLE.

Takes the cases of `sample_pitch_native`, plays key 60 and compares `DM(0x9240A .. 0x9240F)`,
`DM(0x92413)` and `DM(0x92432)` with the header of the stroke. A program with one sample on layer A
is played with `kSmpDynamic` 0 and 2 (Fast Atk); the others as stored. See
`docs/research/synth-sample-loop-words.md`.

    python tools/sample_loop_check.py NATIVE/cases.jsonl LLE_DIR

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import struct
from collections.abc import Iterator, Mapping, Sequence
from pathlib import Path
from typing import NamedTuple

import sample_follow_check as sfc

KEY, NOTE_AT = 60, 3200
# `kSmpDynamic`: the synth section, then sound block A, `+125`
DYNAMICS = ((48 + 327) * 8 + 1472 + 125, 2)
FAST_ATK = 2
PAGE_WORDS, BLOCK = 0x3FE0, 32
START, LOOP, END, START_MOD, DECAY = 0x9240A, 0x9240C, 0x9240E, 0x92413, 0x92432
WORDS = (START, START + 1, LOOP, LOOP + 1, END, END + 1, START_MOD, DECAY)


class Stroke(NamedTuple):
    """The fields of a `\\0stk` header; positions are 32-bit words."""

    w1: int
    w2: int
    w3: int
    decay: int
    header: int
    end: int


def chunks(sample: bytes) -> Iterator[tuple[bytes, bytes]]:
    """`(tag, payload)` of each chunk of an `.nsmp4`."""
    pos = 0x3C
    while pos + 12 <= len(sample):
        size = struct.unpack(">I", sample[pos + 8 : pos + 12])[0]
        yield sample[pos : pos + 4], sample[pos + 12 : pos + 12 + size]
        pos += 12 + size


def stroke(payload: bytes) -> Stroke:
    def u32(at: int) -> int:
        return int.from_bytes(payload[at : at + 4], "big")

    first = 0x44
    while payload[first : first + 4] == bytes(4):
        first += 4
    at, channels = first, payload[8]
    while at + 4 < len(payload):
        head = u32(at)
        frames, bits = (head & 0x3FFF) // channels, (head >> 19 & 0xF) + 1
        at += 4 + (frames * bits + 31) // 32 * channels * 4
    decay = int.from_bytes(payload[0x29:0x2B], "big")
    return Stroke(u32(0x12), u32(0x1B), u32(0x24), decay, first // 4, at // 4)


def fast_attack_off(sample: bytes) -> bool:
    """Whether the style chunk keeps the start at `w1` under Fast Atk."""
    return any(tag == b"\0sty" and payload[:2] == b"\0\1" for tag, payload in chunks(sample))


def aligned(word: int) -> int:
    """The position the ARM sends for a stroke field: the next 32-word block."""
    return (word // BLOCK + 1) * BLOCK


def decay_word(decay: int) -> int:
    return int.from_bytes(struct.pack(">f", -(1.0 - decay * 2.0**-23)), "big")


def differences(words: Mapping[int, int], strokes: Sequence[Stroke], starts: Sequence[str]) -> str:
    """`ok`, or what differs. `starts` names the stroke fields the start may come from."""

    def position(at: int) -> int:
        return words[at] * PAGE_WORDS + words[at + 1]

    found = [s for s in strokes if aligned(s.w3) == position(LOOP)]
    if not found:
        return "NOT a loop start of the sample"
    s = found[0]
    fields = [getattr(s, name) for name in starts]
    field = next((f for f in fields if aligned(f) == position(START)), None)
    if field is None:
        return f"NOT the start of {' or '.join(starts)}"
    if words[START_MOD] != field % BLOCK:
        return "NOT the start modulo 32"
    if position(END) - position(LOOP) != s.end - (s.header + s.w3 - s.w1):
        return "NOT a loop to the end of the stream"
    if words[DECAY] != decay_word(s.decay):
        return f"NOT the decay word of {s.decay}"
    return "ok"


def jobs(case: dict) -> list[tuple[int | None, tuple[str, ...]]]:
    """`(kSmpDynamic to write or None, fields the start may come from)` for a case."""
    layers = {voice["layer"] for key in case["keys"] for voice in key["default"]}
    off = fast_attack_off(Path(case["sample"]).read_bytes())
    fast = "w1" if off else "w2"
    if case["samples"] == 1 and layers == {"a"}:
        return [(0, ("w1",)), (FAST_ATK, (fast,))]
    return [(None, ("w1",) if off else ("w1", "w2"))]


def check(case: dict, run) -> list[str]:
    base = Path(case["program"]).read_bytes()
    sample = Path(case["sample"]).read_bytes()
    strokes = [stroke(p) for tag, p in chunks(sample) if tag == b"\0stk"]
    lines = []
    for dynamics, starts in jobs(case):
        program = base if dynamics is None else sfc.patch(base, dynamics=dynamics)
        _, msgs = run(program, [KEY], NOTE_AT)
        sent: dict[int, set[int]] = {}
        for message in msgs:
            at, value = message.split("=")
            sent.setdefault(int(at, 16), set()).add(int(value, 16))
        label = "as stored" if dynamics is None else f"dynamics {dynamics}"
        if all(len(sent.get(a, ())) == 1 for a in WORDS):
            verdict = differences({a: next(iter(sent[a])) for a in WORDS}, strokes, starts)
        else:
            verdict = "skipped: not one set of record words"
        lines.append(f"{case['slug']} {label}: {verdict}")
    return lines


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    sfc.FIELDS["dynamics"] = DYNAMICS
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]

    def one(case: dict) -> list[str]:
        return check(case, sfc.lle_runner(ns.binary, ns.lle_dir, case))

    with cf.ThreadPoolExecutor(4) as pool:
        lines = [line for done in pool.map(one, cases) for line in done]
    skipped = sum(": skipped" in line for line in lines)
    failed = [line for line in lines if not line.endswith(": ok") and ": skipped" not in line]
    print("\n".join(failed))
    print(f"{len(failed)} of {len(lines) - skipped} notes not as predicted, {skipped} skipped")
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
