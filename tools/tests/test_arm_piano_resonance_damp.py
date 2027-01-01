"""Unit tests for tools/arm_piano_resonance_damp.py (no firmware, no unicorn)."""

import arm_piano_keyup as keyup
import arm_piano_resonance_damp as damp


def test_the_job_records_start_after_the_strikes_own_voices():
    events = [
        keyup.Event(3, "start", 93),
        keyup.Event(3, "start", 94),
        keyup.Event(8, "start", 106),
    ]
    assert damp.job_records(events) == {106}
    assert damp.job_records([]) == set()


def test_only_the_fast_damp_of_a_job_record_counts():
    events = [
        keyup.Event(3, "release", 106, f16=0.9988),
        keyup.Event(3, "release", 107, f16=damp.FAST_DAMP_F16),
        keyup.Event(3, "release", 108, f16=damp.FAST_DAMP_F16),
        keyup.Event(3, "hold", 106, f16=1.0),
    ]
    assert damp.damped(events, {106, 107}) == [107]
