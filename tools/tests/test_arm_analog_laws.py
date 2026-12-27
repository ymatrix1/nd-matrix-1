"""Pure models of `tools/arm_analog_laws.py` (no firmware)."""

import arm_analog_laws as al
import pytest


def test_wheel_is_the_seven_high_bits():
    assert [al.wheel(r) for r in (0, 1, 2, 254, 255)] == [0, 0, 1, 127, 127]


def test_expression_gain_scales_and_clips():
    assert al.expression(128, 0, 0, 0, 255) == 64
    assert al.expression(128, 0, 0, 64, 255) == 127
    assert al.expression(255, 1, 0, 0, 255) == 127


def test_expression_kind_three_uses_the_reference_and_inverts_for_subtype_zero():
    assert al.expression(0, 3, 0, 0, 255) == 127
    assert al.expression(255, 3, 0, 0, 255) == 0
    assert al.expression(255, 3, 1, 0, 255) == 127
    assert al.expression(64, 3, 1, 0, 192) == (64 * 255 // 192) >> 1


def test_aftertouch_takes_the_larger_sensor_and_clips():
    low, high = [i for i in range(128)], [200] * 128
    assert al.aftertouch(20, 0, low, low) == 10
    assert al.aftertouch(0, 255, low, low) == 127
    assert al.aftertouch(0, 0, low, high) == 127


def test_only_the_v166_image_is_accepted():
    al.require_v166(al.V166_IMAGE_LEN)
    with pytest.raises(SystemExit):
        al.require_v166(al.V166_IMAGE_LEN + 928)


def test_every_pedal_type_but_sp2_gives_the_same_value():
    for gain in (0, 9):
        for raw in range(256):
            plain = al.jack_value(raw, 0, gain)
            assert all(al.jack_value(raw, m, gain) == plain for m in range(5))
            assert all(al.jack_value(raw, m, gain, swell=True) == plain for m in range(5))
    # at gain 0 and full reference that value is the 7 high bits of the sample
    assert [al.jack_value(r, 0, 0) for r in range(256)] == [r >> 1 for r in range(256)]


def test_sp2_control_pedal_is_inverted_with_a_heel_dead_zone():
    assert al.jack_value(0, 5, 0) == 127
    assert al.jack_value(240, 5, 0) == 0
    assert al.jack_value(236, 5, 0) > 0


def test_the_gain_setting_adds_at_most_nine_sixty_fourths():
    assert al.jack_value(200, 0, 9) == (200 * 73 >> 6) >> 1
