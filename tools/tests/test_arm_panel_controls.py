import struct

import arm_panel_controls as pc
import pytest


def test_sample_addresses_follow_the_group_counts():
    assert pc.sample_address(0) == 0x8000F808
    assert pc.sample_address(6) == 0x8000F810
    assert pc.sample_address(42) == 0x8000F83F
    with pytest.raises(ValueError):
        pc.sample_address(43)


def test_a_zero_bit_is_a_lit_led_and_narrow_ports_have_eight_columns():
    buffers = [b"\xff" * 32 for _ in range(4)]
    buffers[0] = struct.pack("<8I", *[0xFFFFFFFF] * 7, 0xFFFFFFFE)
    buffers[1] = struct.pack("<8I", 0xFFFFFF7F, *[0xFFFFFFFF] * 7)
    assert pc.lit_leds(buffers) == {7 << 5, 1 << 8 | 7}
    assert sum(pc.PORT_COLUMNS) * 8 == 640


def test_drawbar_samples_run_backwards_and_bars_are_counted():
    assert [pc.drawbar_sample(k) for k in range(9)] == [255, 223, 191, 159, 128, 96, 64, 32, 0]
    assert pc.bar_length({0xE0, 0xE1, 0x08}, 0) == 2
    assert len(pc.POPUPS) == 32 and 15 not in pc.POPUPS
