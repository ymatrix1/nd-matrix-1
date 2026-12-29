import math

import lle_full_census as fc
import pytest
import synth_osc_env_attack as oa


def test_ticks_end_at_the_fractions_of_the_attack():
    assert oa.ticks_of(10.0) == [fc.NOTE_ON + 60, fc.NOTE_ON + 120, fc.NOTE_ON + 180]


def test_the_two_laws_at_the_end_of_the_attack():
    linear, exponential = oa.laws(10.0, fc.NOTE_ON + 240)
    assert linear == 1.0
    assert exponential == pytest.approx(1.0 - math.exp(-1.0))


def test_the_probe_line_gives_the_level():
    report = "x\nprobe pno2:0xc118e+1: peak 0.5, non-finite 0, last [3f000000]\n"
    assert oa.level_of(report) == 0.5
    with pytest.raises(ValueError):
        oa.level_of("no probe")
