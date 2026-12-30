import fx_delay_fb_type_words as t
import pytest
from fx_delay_fb_words import SYNTH_RATE, value


def test_types_without_limits_write_the_plain_words():
    for delay_type in (0, 1, 4, 5, 8, 9, 10):
        assert t.poles(delay_type, 0, 64, SYNTH_RATE) == t.poles(0, 0, 64, SYNTH_RATE)


def test_captured_words_of_the_effect_types():
    # (type, fb, a1, a2) as the ARM wrote them on a synth unit, filter Bypass
    for delay_type, fb, a1, a2 in (
        (2, 0, 0x3F7F71D8, 0xBF1087C7),
        (6, 64, 0x3F7F71D8, 0xBF30D020),
        (0, 64, 0x3F7FD094, 0xBE7D5525),
    ):
        got = t.poles(delay_type, 0, fb, SYNTH_RATE)
        assert all(abs(g - value(w)) <= t.MAX_ABS for g, w in zip(got, (a1, a2)))


def test_flam_left_feedback_matches_the_captured_words():
    assert t.left_feedback(8, 64, 250.0) == pytest.approx(0.4498676, rel=t.MAX_REL)
    assert t.left_feedback(9, 64, 250.0) == pytest.approx(0.4016035, rel=t.MAX_REL)
    assert t.left_feedback(0, 64, 250.0) == pytest.approx(64 / 127)


def test_delay_state_and_sweep():
    assert t.delay_state({10: 0x1206B0, 12: 99}) == 99
    with pytest.raises(ValueError):
        t.delay_state({10: 1})
    assert len(t.sweep(0, 7)) == 128
    assert t.sweep(0, 0) == t.sweep(4, 7) == t.SOME_FB
