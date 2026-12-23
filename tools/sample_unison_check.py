#!/usr/bin/env python3
"""What Unison does on a sample layer, asked of the LLE: the facts `synth/sample_unison.rs` is
built on.

Takes plain cases of `sample_pitch_native` (one SAMPLE layer A, no Unison, no tune), predicts from
the sample's `\\0map` chunk which zones the extra voices play, how wide and how far apart, then
patches Unison 1 to 3 into the program and reads the SY voices. Then it does the same with notes
held under Legato and with a coarse tune. See `docs/research/synth-sample-unison.md`.

    python tools/sample_unison_check.py NATIVE/cases.jsonl LLE_DIR --slug SLUG [--slug SLUG ...]

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import math
import struct
from collections.abc import Sequence
from pathlib import Path

import sample_follow_check as sfc
import sample_tune_check as stc

KEYS = (36, 40, 43, 48, 55, 58, 59, 60, 61, 63, 65, 71, 72, 84, 96)
# per setting: the detune of the left-heavy voice, cents
DETUNE = {1: 0.0, 2: 0.573, 3: 1.525}
GAIN_TOLERANCE, CENTS_TOLERANCE = 2e-3, 0.05
NOTE_AT = 3200
# (keys held in turn, coarse tune): one key is a Poly note, several are played Legato
HELD = [
    ([48, 53], 0),
    ([48, 60], 0),
    ([48, 72], 0),
    ([48, 79], 0),
    ([60, 48], 0),
    ([36, 72], 0),
    ([48, 55], -7),
    ([60], 7),
    ([48], -5),
]


def map_chunk(sample: bytes) -> bytes:
    """The payload of the `\\0map` chunk of an `.nsmp4`."""
    pos = 0x3C
    while pos + 12 <= len(sample):
        size = struct.unpack(">I", sample[pos + 8 : pos + 12])[0]
        if sample[pos : pos + 4] == b"\0map":
            return sample[pos + 12 : pos + 12 + size]
        pos += 12 + size
    raise ValueError("no map chunk")


class SampleMap:
    """The zone records and Unison fields of a map chunk."""

    def __init__(self, payload: bytes):
        self.keys = [tuple(payload[12 + 10 * k : 16 + 10 * k]) for k in range(128)]
        self.width = tuple(payload[0x510:0x513])
        self.centre = int.from_bytes(payload[0x51D:0x520], "big") / 2**20
        count = int.from_bytes(payload[0x524:0x526], "big")
        # (root, high key, low key)
        self.zones = [tuple(payload[0x526 + 16 * i : 0x529 + 16 * i]) for i in range(count)]

    def root(self, key: int) -> int:
        """The root of the zone a key plays."""
        for root, high, low in self.zones:
            if low <= key <= high:
                return root
        return min(self.zones, key=lambda z: abs(z[0] - key))[0]

    def voices(self, key: int, level: int) -> list[tuple[int, float, float, float]]:
        """`(zone root, left, right, detune cents)` of each voice of a note."""
        own = self.root(key)
        a, b, c, d = self.keys[key]

        def other(first: int, second: int, taken: int) -> int:
            return self.root(first) if self.root(first) != taken else self.root(second)

        first = other(c, d, own)
        second = other(a, b, first)
        width = self.width[level - 1]
        w = width / 100.0
        strong, weak = math.sqrt((1 + w) / 2), math.sqrt((1 - w) / 2)
        cents = DETUNE[level] if width else 0.0
        if level == 3:
            return [
                (own, self.centre, self.centre, 0.0),
                (first, strong, weak, cents),
                (second, weak, strong, -cents),
            ]
        return [(own, strong, weak, cents), (first, weak, strong, -cents)]


def as_float(word: int) -> float:
    return struct.unpack(">f", word.to_bytes(4, "big"))[0]


def measured(state: list[dict], msgs: Sequence[str], zones: list[dict]) -> list[tuple]:
    """The playing voices in the form of [`SampleMap.voices`], from the zone word and the pan
    words of each voice."""
    sent = dict((int(a, 16), int(v, 16)) for a, v in (m.split("=") for m in msgs))
    out = []
    for voice in state:
        if voice["step"] in sfc.IDLE:
            continue
        word = as_float(voice["word"])
        zone = min(zones, key=lambda z: abs(math.log2(word / as_float(z["word"]))))
        base = 0x9242D + 0x38 * voice["voice"]
        left, right = (as_float(sent[base + k]) if base + k in sent else 1.0 for k in (7, 8))
        # a smaller zone word plays higher
        cents = -1200.0 * math.log2(word / as_float(zone["word"]))
        out.append((zone["root"], left, right, cents))
    return out


def differences(want: list[tuple], got: list[tuple], offset: float = 0.0) -> str:
    """`ok`, or what differs between the predicted and the measured voices. `offset` is what the
    sample's zone words are off without Unison (15.6 cents for some factory samples)."""
    if [v[0] for v in want] != [v[0] for v in got]:
        return f"NOT the zones: {[v[0] for v in got]}, predicted {[v[0] for v in want]}"
    for i, (w, g) in enumerate(zip(want, got, strict=True)):
        if max(abs(w[1] - g[1]), abs(w[2] - g[2])) > GAIN_TOLERANCE:
            return f"NOT the pan of voice {i}: {g[1]:.4f} {g[2]:.4f}"
        if abs(w[3] - (g[3] - offset)) > CENTS_TOLERANCE:
            return f"NOT the detune of voice {i}: {g[3] - offset:+.3f} cents"
    return "ok"


def target(keys: Sequence[int], coarse: int) -> tuple[int, int]:
    """`(key whose voices play, pitch)` after the notes of a held case."""
    pitch = keys[-1] + coarse
    if len(keys) == 1:
        return keys[0], pitch
    slots = sfc.slot_keys(keys[0])
    return slots[sfc.slot_of(pitch - slots[0])], pitch


def pitched(reference: list[dict], held: list[dict], semitones: int) -> str:
    """`ok` when each held voice steps `semitones` above the same voice of the reference."""
    steps = [[v["step"] for v in s if v["step"] not in sfc.IDLE] for s in (reference, held)]
    if len(steps[0]) != len(steps[1]):
        return f"NOT {len(steps[0])} voices: {len(steps[1])} play"
    for i, (ref, got) in enumerate(zip(*steps, strict=True)):
        off = sfc.cents(got, ref * 2.0 ** (semitones / 12.0))
        if abs(off) > sfc.TOLERANCE_CENTS:
            return f"NOT the pitch of voice {i}: {off:+.1f} cents"
    return "ok"


def check_held(case: dict, run, data: SampleMap) -> list[str]:
    base = Path(case["program"]).read_bytes()

    def one(job: tuple[int, tuple[list[int], int]]) -> str:
        level, (keys, coarse) = job
        key, pitch = target(keys, coarse)
        legato = int(len(keys) > 1)

        def state(unison: int, notes: list[int], tune: int, held: int):
            program = stc.set_tune(sfc.patch(base, unison=unison, legato=held), tune, 0)
            # late enough that the fade of a change of slot is over
            tick = sfc.FIRST_TICK + sfc.NOTE_TICKS * len(notes) + 800
            return run(program, notes, tick)

        dry, dry_msgs = state(0, [key], 0, 0)
        ref, _ = state(level, [key], 0, 0)
        held, msgs = state(level, keys, coarse, legato)
        offset = measured(dry, list(dry_msgs), case["zones"])[0][3]
        got = measured(held, list(msgs), case["zones"])
        verdict = differences(data.voices(key, level), got, offset)
        if verdict == "ok":
            verdict = pitched(ref, held, pitch - key)
        tune = f" coarse {coarse:+d}" if coarse else ""
        notes = ">".join(map(str, keys))
        return f"{case['slug']} unison {level} held {notes}{tune}: {verdict}"

    with cf.ThreadPoolExecutor(4) as pool:
        return list(pool.map(one, [(u, c) for u in (1, 2, 3) for c in HELD]))


def check(case: dict, run, keys: Sequence[int]) -> list[str]:
    base = Path(case["program"]).read_bytes()
    data = SampleMap(map_chunk(Path(case["sample"]).read_bytes()))

    def voices_at(job: tuple[int, int]) -> list[tuple]:
        level, key = job
        state, msgs = run(sfc.patch(base, unison=level), [key], NOTE_AT)
        return measured(state, list(msgs), case["zones"])

    jobs = [(u, k) for u in (0, 1, 2, 3) for k in keys]
    with cf.ThreadPoolExecutor(4) as pool:
        got = dict(zip(jobs, pool.map(voices_at, jobs), strict=True))
    lines = []
    for level, key in jobs[len(keys) :]:
        verdict = differences(data.voices(key, level), got[level, key], got[0, key][0][3])
        lines.append(f"{case['slug']} unison {level} key {key}: {verdict}")
    return lines + check_held(case, run, data)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--slug", action="append", required=True)
    ap.add_argument("--key", type=int, action="append", help="default: a fixed list")
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    lines = []
    for slug in ns.slug:
        case = next(c for c in cases if c["slug"] == slug)
        lines += check(case, sfc.lle_runner(ns.binary, ns.lle_dir, case), ns.key or KEYS)
    failed = [line for line in lines if not line.endswith(": ok")]
    print("\n".join(failed))
    print(f"{len(failed)} of {len(lines)} notes not as predicted")
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
