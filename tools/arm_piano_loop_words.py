#!/usr/bin/env python3
"""The loop and decay words the ARM writes to the SMP, against the stroke record fields.

`smp_stream_end.py` read them for two strokes of one sound at their root. This strikes several keys
of several `.npno` sounds in the ARM emulator, finds the stroke record of every voice by its four
stream words and compares the in-loop rate count `F+6` with `2 * -i16` of record byte `0x38`, the
law the engine uses (`cbin::piano_sample::parse_loop`, `piano/sample_loop.rs`).

    python tools/arm_piano_loop_words.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno" --keys 36 60 67 84

Reads the local firmware only; prints derived numbers (never commit the firmware or the sounds).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arm_piano_string_res_voices as voices  # noqa: E402
import smp_stream_end as se  # noqa: E402

VOICES = 32  # the first voices of the pool, the ones a fresh boot allocates
MAX_STROKES = 4096
FIELDS = ("loop_start", "loop_len", "loop_end", "end")


def find_stroke(npno: bytes, words: dict[str, int]) -> tuple[int, dict[str, int]] | None:
    """Index and fields of the stroke record whose stream words equal `words`."""
    for index in range(MAX_STROKES):
        record = se.stroke_record(npno, index)
        if len(record) < se.STROKE_RECORD:
            break
        fields = se.npno_loop_fields(record)
        if all(fields[k] == words[k] for k in FIELDS):
            return index, fields
    return None


def check_voice(
    npno: bytes, msgs: dict[int, list[tuple[int, int]]], voice: int, slot: int
) -> dict | None:
    """One started voice: its stroke, the ARM's `F+6` count and the law's; `None` if not started
    or not looping. `slot` is the request block of the voice: the voice's place among those the
    strike starts (not the voice number)."""
    words = se.record_words(msgs, voice)
    rates = se.request_rates(msgs, slot)
    if any(k not in words for k in (-9, -8, -7)) or rates is None:
        return None
    stream = se.loop_words(words)
    if stream["loop_len"] == 0:
        return None
    found = find_stroke(npno, stream)
    if found is None:
        return {"stroke": None, "arm_d": se.rate_count(rates[0]), "law_d": None, **stream}
    index, fields = found
    return {
        "stroke": index,
        "arm_d": se.rate_count(rates[0]),
        "law_d": 2 * -min(fields["loop_decay"], 0),
        **stream,
    }


def agrees(row: dict) -> bool:
    """The record was found and the rate count is the law's within one LSB of the float word."""
    return row["stroke"] is not None and abs(row["arm_d"] - row["law_d"]) <= 1


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True, nargs="+")
    ap.add_argument("--keys", type=int, nargs="+", default=[36, 48, 60, 67, 84])
    ap.add_argument("--velocity", type=int, default=100)
    ns = ap.parse_args(argv)
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast

    total = bad = 0
    for name in ns.npno:
        full = pl.read_npno(ns.ns4b, name, limit=1 << 20)
        for key in ns.keys:
            # a fresh rig per key: the voice allocator is not restored by a snapshot, and voice
            # numbers far into the pool have their records elsewhere. String Res off: its job
            # waits for a DSP read the emulator never answers
            rig, _counts, restore = voices.prepare(
                argparse.Namespace(**{**vars(ns), "npno": name}), voices.QUIET_WORD
            )
            restore(ast.snapshot(rig.emu), 0)
            rig.send(kd.note_on(key, ns.velocity))
            msgs: dict[int, list[tuple[int, int]]] = {}
            for tick, message in rig.tick(200):
                if message.chip == "SMP" and message.path == 1:
                    msgs.setdefault(tick, []).append((message.dm_word, message.word2))
            started = [v for v in range(VOICES) if -9 in se.record_words(msgs, v)]
            for slot, voice in enumerate(started):
                row = check_voice(full, msgs, voice, slot)
                if row is None:
                    continue
                total += 1
                bad += not agrees(row)
                share = row["loop_len"] / row["end"]
                print(
                    f"{Path(name).stem} key {key} voice {voice}: stroke {row['stroke']} "
                    f"loop {row['loop_start']}+{row['loop_len']} of {row['end']} ({share:.1%}) "
                    f"F+6 d={row['arm_d']} law {row['law_d']}"
                )
    print(f"{total} looped voices, {bad} disagree")
    return 0 if total and not bad else 1


if __name__ == "__main__":
    sys.exit(main())
