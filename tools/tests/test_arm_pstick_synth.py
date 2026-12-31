import arm_pstick_synth as ps
import pytest


def test_patch_sets_the_switch_and_range_bits_only():
    blank = bytes(868)
    out = ps.patch(blank, 1, 9)
    changed = [i for i in range(len(blank) * 8) if out[i // 8] >> (7 - i % 8) & 1]
    assert changed == [3314, 3315, 3318]
    assert ps.patch(out, 0, 0) == blank


def test_patch_refuses_a_value_wider_than_the_field():
    with pytest.raises(ValueError):
        ps.patch(bytes(868), 1, 16)


def test_semitones_reads_signed_q8_24():
    assert ps.semitones(0x02000000) == 2.0
    assert ps.semitones(0xFE000000) == -2.0


def test_every_range_is_a_case_and_the_centre_is_a_value():
    assert [i for on, i in ps.CASES if on] == list(range(10))
    assert 8192 in ps.VALUES
