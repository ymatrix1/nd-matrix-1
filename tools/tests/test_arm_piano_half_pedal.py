"""Unit tests for tools/arm_piano_half_pedal.py (no firmware, no unicorn)."""

from __future__ import annotations

import struct
from dataclasses import dataclass

import arm_piano_half_pedal as hp


@dataclass(frozen=True)
class Ev:
    record: int
    kind: str
    f16: float


def test_the_table_is_the_negated_q23_words() -> None:
    image = bytearray(hp.TABLE_AT + 4 * hp.ENTRIES)
    image[hp.TABLE_AT + 4 : hp.TABLE_AT + 8] = struct.pack("<i", -(1 << 22))
    assert hp.table(bytes(image))[1] == 0.5


def test_each_class_reads_its_own_entries() -> None:
    f16 = [i / 100 for i in range(hp.ENTRIES)]
    assert hp.expected(f16, 5, 46) == {80: 0.74, 81: 0.61}
    assert hp.expected(f16, 5, 90) == {80: 1.0, 81: 1.0}, "the table ends at code 100"
    assert hp.expected(f16, 15, 45) == {80: 0.45}
    assert hp.expected(f16, 4, 13) == {80: 1.0}


def test_the_damping_is_not_the_release() -> None:
    events = [Ev(80, "release", hp.DAMP_F16), Ev(81, "release", 0.999), Ev(80, "ramp", 1.0)]
    assert hp.observed(events) == {81: 0.999}
