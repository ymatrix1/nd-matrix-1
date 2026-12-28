"""Unit tests for tools/lle_piano_meter.py (no firmware)."""

import lle_full_census as census
import lle_piano_meter as meter
import pytest


def test_the_live_meter_bytes_are_signed_db_and_free_voices_are_left_out():
    report = "x\nprobe smp:0x92772+4: peak 0.0, first non-zero tick 1, last [a0f1f2f2 a0a0a0a0]\n"
    assert meter.meter_levels(report) == [-15, -14, -14]


def test_a_report_without_the_probe_is_an_error():
    with pytest.raises(ValueError):
        meter.meter_levels("nothing")


def test_the_note_is_held():
    assert meter.held_events(90) == [f"{census.NOTE_ON}:on:{census.NOTE}:90"]
