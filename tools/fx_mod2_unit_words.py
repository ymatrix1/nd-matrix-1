#!/usr/bin/env python3
"""Do the synth layers' Mod 2 words differ from the piano layers' by more than the frame rate?

The synth FX unit runs at `2F` = 86,805 Hz and the piano and organ units at `F` = 43,402 Hz. The
port plays the piano words on every layer, rescaled to the host rate. This compares, from the
committed captures (`fx-type-words.csv`, `fx-param-fits.csv`), every `kFx2Type` word and every
`kFx2Amt` / `kFx2Rate` law of the synth unit with the piano unit and sorts each difference:

* `same`: the same word;
* `double`: twice within 1e-6 (the ARM rounds each unit on its own), a delay or swing in frames
  that keeps its duration at `2F`;
* `filter`: both words are the coefficient of one corner frequency at their own rate;
* `other`: neither.

    python tools/fx_mod2_unit_words.py

Findings: `docs/research/fx-mod2-unit-words.md`. Reads committed data only.
"""

from __future__ import annotations

import csv
import math
import struct
from collections import Counter
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "docs/research/data"
F = 43_402.34375
RATE = {"piano": F, "organ": F, "synth": 2 * F}


def _quartet(hz: float, pole: int, neg: int, low: int, high: int) -> dict:
    """A first order section: the pole, its negative and the two gains `(1 -+ a) / 2`."""
    return {pole: ("pole", hz), neg: ("neg", hz), low: ("low", hz), high: ("high", hz)}


#: `kFx2Type` -> `{offset from I1: (role, corner in Hz)}` of the filter coefficients.
FILTERS = {
    5: _quartet(300.0, 9, 20, 19, 7) | _quartet(1300.0, 16, 10, 8, 15),
    6: _quartet(300.0, -19, -8, -9, -21) | _quartet(1300.0, -12, -18, -20, -13),
    11: {17: ("pole", 1200.0), 18: ("pole", 1200.0), 15: ("low", 1200.0), 16: ("high", 1200.0)},
}


def number(word: int) -> float:
    """A captured word as a number: a float, or a small signed integer."""
    value = struct.unpack("<f", struct.pack("<I", word))[0]
    if math.isnan(value) or (value != 0.0 and abs(value) < 1e-30):
        return float(word - (1 << 32) if word >> 31 else word)
    return value


def coefficient(role: str, hz: float, rate: float) -> float:
    """The bilinear first order coefficient of `role` for a corner at `hz`."""
    t = math.tan(math.pi * hz / rate)
    a = (1.0 - t) / (1.0 + t)
    return {"pole": a, "neg": -a, "low": (1.0 - a) / 2.0, "high": (1.0 + a) / 2.0}[role]


def classify(ty: int, offset: int, synth: int, piano: int) -> str:
    """Class of one pair of words of `kFx2Type` `ty` at `offset`."""
    if synth == piano:
        return "same"
    if math.isclose(number(synth), 2.0 * number(piano), rel_tol=1e-6):
        return "double"
    role = FILTERS.get(ty, {}).get(offset)
    if role and all(
        abs(number(word) - coefficient(*role, RATE[kind])) < 2e-6
        for kind, word in (("synth", synth), ("piano", piano))
    ):
        return "filter"
    return "other"


def type_words(path: Path = DATA / "fx-type-words.csv") -> dict:
    """`{(type, offset, write): {kind: word}}` of every word the ARM writes at a `kFx2Type` change.
    `write` counts the writes of one unit to one offset, in capture order."""
    out: dict = {}
    writes: Counter = Counter()
    with path.open() as f:
        for row in csv.DictReader(f):
            if row["slot"] != "Fx2":
                continue
            at, kind = (int(row["type"]), int(row["ctx"])), row["kinds"]
            out.setdefault((*at, writes[(*at, kind)]), {})[kind] = int(row["word"], 16)
            writes[(*at, kind)] += 1
    return out


def law_words(path: Path = DATA / "fx-param-fits.csv") -> dict:
    """`{(type, id, offset, value): {kind: word}}` of the `kFx2Amt` / `kFx2Rate` samples."""
    out: dict = {}
    with path.open() as f:
        for row in csv.DictReader(f):
            if row["slot"] != "Fx2":
                continue
            key = (int(row["type"]), row["id"].rsplit("_", 1)[-1], int(row["ctx"]))
            for sample in row["samples"].split(";"):
                value, word = sample.split(":")
                for kind in row["kinds"].split("+"):
                    out.setdefault((*key, int(value)), {})[kind] = int(word, 16)
    return out


def compare(words: dict) -> dict:
    """`{key: class}` over the keys that both the synth and the piano unit hold. A key starts with
    the type and holds the offset second (type words) or third (laws, after the parameter id)."""
    out = {}
    for key, kinds in words.items():
        if "synth" in kinds and "piano" in kinds:
            offset = key[2] if isinstance(key[1], str) else key[1]
            out[key] = classify(key[0], offset, kinds["synth"], kinds["piano"])
    return out


def main() -> int:
    others = 0
    for name, words in (("type words", type_words()), ("law samples", law_words())):
        classes = compare(words)
        counts = Counter(classes.values())
        print(f"{name}: {len(classes)} pairs, " + ", ".join(f"{k} {counts[k]}" for k in counts))
        for key, kind in sorted(classes.items()):
            if kind == "other":
                others += 1
                print("  other:", key, {k: f"{number(w):g}" for k, w in words[key].items()})
    return 0 if others == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
