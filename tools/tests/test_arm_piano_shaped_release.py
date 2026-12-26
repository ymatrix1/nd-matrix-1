"""Unit tests for tools/arm_piano_shaped_release.py (no firmware, no unicorn)."""

from __future__ import annotations

import struct
from dataclasses import dataclass

import arm_piano_shaped_release as sr


@dataclass(frozen=True)
class Ev:
    kind: str
    f16: float
    f14: float
    f12: float


def test_a_table_is_fifty_words_and_the_words_are_q23() -> None:
    image = bytes(4) + struct.pack("<50i", *range(1 << 23, (1 << 23) + 50))
    a = sr.table(image, 4)
    assert a[3] == (1 << 23) + 3
    assert sr.expected_words(a, a, 0) == (1.0, -1.0)


def test_the_damping_and_the_ramp_events_are_left_out() -> None:
    events = [
        Ev("release", sr.DAMP_F16, 1.0, 0.0),
        Ev("ramp", 1.0, 2.0, 2.0),
        Ev("hold", 1.0, 1.5, -0.5),
    ]
    assert sr.release_words(events) == [(1.5, -0.5)]


def test_every_record_has_to_carry_the_expected_words() -> None:
    assert sr.matches([(1.5, -0.5), (1.5, -0.5)], (1.5, -0.5))
    assert not sr.matches([(1.5, -0.5), (1.0, 0.0)], (1.5, -0.5))
    assert not sr.matches([], (1.5, -0.5))
