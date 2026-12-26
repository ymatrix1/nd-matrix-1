"""Pure helpers of `tools/quiet_filter_ablation.py` (synthetic bytes)."""

import numpy as np
import quiet_filter_ablation as q
import sample_follow_check as sfc


def test_filter_off_clears_the_three_enable_bits_only():
    program = bytes([0xFF]) * 868
    out = q.filter_off(program)
    bits = [sfc.FIELDS[f"filter_on_{n}"][0] for n in range(3)]
    assert bits == [4812, 5196, 5580]
    assert [out[b // 8] >> (7 - b % 8) & 1 for b in bits] == [0, 0, 0]
    changed = {i for i in range(len(out)) if out[i] != program[i]}
    assert changed <= {b // 8 for b in bits} | set(range(24, 28))


def test_row_of_is_relative_to_the_census_median():
    row = q.row_of("Bank_D__Glow_Chords_Whl", "stored", -40.0, -53.3)
    assert row["program"] == "Bank D/Glow Chords Whl"
    assert row["rel_db"] == "-24.0"


def test_with_lead_shifts_the_note_to_its_census_tick():
    x = q.with_lead(np.ones((2, 2), np.float32))
    assert len(x) == q.LEAD + 2
    assert not x[: q.LEAD].any()
