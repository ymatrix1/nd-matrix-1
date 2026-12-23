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
