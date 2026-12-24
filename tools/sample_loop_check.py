#!/usr/bin/env python3
"""The record words a SAMPLE note sends for its start and loop, asked of the LLE.

Takes the cases of `sample_pitch_native`, plays key 60 and compares `DM(0x9240A .. 0x9240F)`,
`DM(0x92413)` and `DM(0x92432)` with the header of the stroke. A program with one sample on layer A
is played with `kSmpDynamic` 0 and 2 (Fast Atk); the others as stored. See
`docs/research/synth-sample-loop-words.md`.

    python tools/sample_loop_check.py NATIVE/cases.jsonl LLE_DIR
    python tools/sample_loop_check.py NATIVE/cases.jsonl LLE_DIR --strokes      # `w2`, no LLE
    python tools/sample_loop_check.py NATIVE/cases.jsonl LLE_DIR --velocity 6   # 30 against 127

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import struct
import subprocess
import tempfile
from collections.abc import Iterator, Mapping, Sequence
from pathlib import Path
from typing import NamedTuple

import sample_follow_check as sfc
import sample_pitch_census as spc

KEY, NOTE_AT = 60, 3200
# `kSmpDynamic`: the synth section, then sound block A, `+125`
DYNAMICS = ((48 + 327) * 8 + 1472 + 125, 2)
FAST_ATK = 2
PAGE_WORDS, BLOCK = 0x3FE0, 32
START, LOOP, END, START_MOD, DECAY = 0x9240A, 0x9240C, 0x9240E, 0x92413, 0x92432
WORDS = (START, START + 1, LOOP, LOOP + 1, END, END + 1, START_MOD, DECAY)
# amp velocity `+216`, filter velocity `+339` and filter on `+340` of sound block A
VELOCITY_ON = {"ampvel": (DYNAMICS[0] + 91, 2), "fvel": (DYNAMICS[0] + 214, 1)}
VELOCITY_ON["fon"] = (DYNAMICS[0] + 215, 1)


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


def frame_orders(payload: bytes) -> dict[int, int]:
    """LPC order of each frame of a `\\0stk` stream, by its word counted from `w1`."""
    s, channels, orders = stroke(payload), payload[8], {}
    at = s.header
    while at < s.end:
        head = int.from_bytes(payload[4 * at : 4 * at + 4], "big")
        orders[at - s.header] = head >> 14 & 7
        frames, bits = (head & 0x3FFF) // channels, (head >> 19 & 0xF) + 1
        at += 1 + (frames * bits + 31) // 32 * channels
    return orders


def w2_counts(samples: Sequence[bytes]) -> tuple[int, int, int]:
    """Strokes, those whose `w2` starts a frame, and those where that frame has LPC order 0."""
    total = boundary = independent = 0
    for sample in samples:
        for tag, payload in chunks(sample):
            if tag != b"\0stk":
                continue
            s = stroke(payload)
            order = frame_orders(payload).get(s.w2 - s.w1)
            total, boundary = total + 1, boundary + (order is not None)
            independent += order == 0
    return total, boundary, independent


def changed(low: Mapping[str, set[str]], high: Mapping[str, set[str]]) -> list[str]:
    """The words (`node:address`) whose values differ between two runs."""
    return sorted(w for w in set(low) | set(high) if low.get(w) != high.get(w))


def all_words(binary: Path, lle_dir: Path, case: dict, program: bytes, velocity: int) -> dict:
    """Every word every DSP is sent for one note."""
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / Path(case["program"]).name
        path.write_bytes(program)
        image = spc.image_dir(lle_dir, Path(tmp) / "img", path)
        msgs = Path(tmp) / "msgs"
        cmd = [str(binary), "--dir", str(image), "--ticks", str(NOTE_AT), "--runs", "1"]
        cmd += ["--keep-boot-ports", "--volume", "127", "--sample", case["sample"]]
        cmd += ["--dump-msgs", str(msgs), "--note-on", f"2000:{KEY}:{velocity}"]
        subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=True)
        return read_words(msgs)


def read_words(msgs: Path) -> dict[str, set[str]]:
    """`node:address` to the values of a `--dump-msgs` directory. A dump the runner marked as cut
    off is refused: two equal halves would read as "nothing changed"."""
    cut = sorted(mark.name for mark in msgs.glob("*-TRUNCATED.txt"))
    if cut:
        raise RuntimeError(f"incomplete message dump: {', '.join(cut)}")
    out: dict[str, set[str]] = {}
    for node in sorted(msgs.glob("*.msgs")):
        for message in node.read_text().split():
            if ":" not in message or "=" not in message:
                continue
            address, value = message.split(":", 1)[-1].split("=")
            out.setdefault(f"{node.stem}:{address}", set()).add(value)
    return out


def velocity_report(binary: Path, lle_dir: Path, cases: Sequence[dict]) -> list[str]:
    """Per case and `kSmpDynamic`, the words that follow the velocity (30 against 127)."""
    sfc.FIELDS.update(VELOCITY_ON)

    def one(job: tuple[dict, int]) -> str:
        case, dynamics = job
        base = Path(case["program"]).read_bytes()
        program = sfc.patch(base, dynamics=dynamics, ampvel=3, fvel=1, fon=1)
        low, high = (all_words(binary, lle_dir, case, program, v) for v in (30, 127))
        return f"{case['slug']} dynamics {dynamics}: {', '.join(changed(low, high)) or 'none'}"

    with cf.ThreadPoolExecutor(4) as pool:
        return list(pool.map(one, [(c, d) for c in cases for d in range(4)]))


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


def single_layer(case: dict) -> bool:
    """One sample on layer A only, so a layer A sound field reaches every voice."""
    layers = {voice["layer"] for key in case["keys"] for voice in key["default"]}
    return case["samples"] == 1 and layers == {"a"}


def jobs(case: dict) -> list[tuple[int | None, tuple[str, ...]]]:
    """`(kSmpDynamic to write or None, fields the start may come from)` for a case."""
    off = fast_attack_off(Path(case["sample"]).read_bytes())
    fast = "w1" if off else "w2"
    if single_layer(case):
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
    ap.add_argument("--strokes", action="store_true", help="count the frames at `w2`, no LLE")
    ap.add_argument(
        "--velocity", type=int, metavar="N", help="velocity words of N single layer cases"
    )
    ns = ap.parse_args(argv)
    sfc.FIELDS["dynamics"] = DYNAMICS
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    if ns.strokes:
        paths = sorted({case["sample"] for case in cases})
        total, boundary, independent = w2_counts([Path(path).read_bytes() for path in paths])
        print(f"{len(paths)} samples, {total} strokes: `w2` starts a frame on {boundary},")
        print(f"of LPC order 0 on {independent}")
        return int(not total == boundary == independent)
    if ns.velocity:
        chosen = [case for case in cases if single_layer(case)][: ns.velocity]
        print("\n".join(velocity_report(ns.binary, ns.lle_dir, chosen)))
        return 0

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
