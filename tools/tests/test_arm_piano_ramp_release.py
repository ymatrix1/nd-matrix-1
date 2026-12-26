"""Tests of the pure helpers of `arm_piano_ramp_release.py` (no firmware needed)."""

import struct

import arm_piano_ramp_release as rr


def test_times_and_counts_equal_the_runs():
    for code, us, n in [(20, 10_000, 220), (23, 14_100, 310), (28, 25_100, 553)]:
        assert (rr.ramp_time_us(code), rr.ramp_updates(code)) == (us, n)
    assert rr.ramp_time_us(255) == 100_000_000


def test_table_mismatches_names_the_codes_that_differ():
    words = [rr.ramp_time_us(i) for i in range(rr.CODES)]
    assert rr.table_mismatches(struct.pack(f"<{rr.CODES}I", *words), rr.TABLE) == []
    words[5] += 1
    assert rr.table_mismatches(struct.pack(f"<{rr.CODES}I", *words), rr.TABLE) == [5]


def test_step_word_is_the_truncated_q23_quotient():
    assert rr.step_word(0.5, 1750) == -2396 / (1 << 23)


def test_steps_must_be_written_and_all_equal():
    assert rr.steps_match([-0.5, -0.5], -0.5)
    assert not rr.steps_match([], -0.5)
    assert not rr.steps_match([-0.5, -0.25], -0.5)
