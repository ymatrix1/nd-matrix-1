"""Tests of the pure helper of `arm_piano_string_res_voices.py` (no firmware needed)."""

import arm_piano_string_res_voices as sv


def test_the_summary_lists_the_records_in_order():
    assert sv.summary(114, 2, 1, [81, 80]) == (
        "114 level reads, 2 voice builds, 1 level sums, 2 voice starts on records [80, 81]"
    )
