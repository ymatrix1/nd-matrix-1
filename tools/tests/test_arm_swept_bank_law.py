"""`tools/arm_swept_bank_law.py`: the laws on synthetic rows and tables (no firmware)."""

import math

import arm_swept_bank_law as t

RAMP = tuple(float(i) for i in range(t.STEPS))
GAINS = tuple(t.f32(10 ** ((-20 + 40 * i / 127) / 20)) for i in range(t.STEPS))


def test_the_log_position_runs_from_65_hz_to_8_khz():
    assert t.log_position(65.0, math.log) == 0.0
    assert abs(t.log_position(8000.0, math.log) - 1.0) < 1e-6
    assert t.log_position(0.0, math.log) == 0.0
    assert t.log_position(32.5, math.log) < 0.0


def test_the_three_points_sit_at_steps_40_64_and_88():
    points = (0.25, 0.5, 1.0)
    assert [t.position(s, points) for s in t.POINT_STEPS] == list(points)
    assert t.position(52, points) == 0.375
    # the outer slopes continue past the outer points
    assert t.position(16, points) == 0.0
    assert t.position(112, points) == 1.5


def test_the_gain_is_held_outside_the_outer_points():
    points = (-12.0, 0.0, 6.0)
    assert [t.gain_db(s, points) for s in (0, 39, 40)] == [-12.0, -12.0, -12.0]
    assert [t.gain_db(s, points) for s in (64, 88, 89, 127)] == [0.0, 6.0, 6.0, 6.0]
    assert t.gain_db(52, points) == -6.0


def test_the_lookup_interpolates_and_holds_its_ends():
    assert t.lookup(RAMP, -0.5) == 0.0
    assert t.lookup(RAMP, 1.5) == 127.0
    assert t.lookup(RAMP, 1.0) == 127.0
    assert abs(t.lookup(RAMP, 0.5) - 63.5) < 1e-5


def test_the_linear_gain_clamps_at_20_db():
    assert t.linear_gain(-30.0, GAINS) == GAINS[0]
    assert t.linear_gain(30.0, GAINS) == GAINS[127]
    assert abs(t.linear_gain(0.0, GAINS) - 1.0) < 1e-3


def test_the_short_float_keeps_sign_exponent_and_11_mantissa_bits():
    assert t.short_float(1.0) == 0x3800
    assert t.short_float(-1.5) == 0x8000 | 0x3800 | 0x400
    assert t.short_float(2.0) == 0x4000


def test_the_six_tables_take_their_rows_and_gains():
    rows = [(float(k + 1),) * t.STEPS for k in range(t.ROWS)]
    out = t.build((65.0, 700.0, 8000.0), (0.0,) * 3, (20.0,) * 3, rows, GAINS, math.log)
    assert [len(table) for table in out] == [t.STEPS] * 6
    unity = t.short_float(t.linear_gain(0.0, GAINS))
    assert out[0][0] == unity << 16 | t.short_float(10.0)
    assert out[1][0] == t.short_float(2.0) << 16 | t.short_float(1.0)
    assert [table[0] for table in out[2:]] == [t.bits(v) for v in (6.0, 5.0, -4.0, -3.0)]


def test_random_cases_are_reproducible_and_name_a_row_set():
    import random

    a = t.random_case(random.Random(3))
    assert a == t.random_case(random.Random(3))
    assert a[3] in t.ROW_SET


def test_rows_are_read_from_the_named_set():
    image = bytearray(t.BANK_ADDR - t.BASE + 3 * t.ROWS * t.STEPS * 4)
    start = t.BANK_ADDR - t.BASE + t.ROWS * t.STEPS * 4
    image[start : start + 4] = (0x3F800000).to_bytes(4, "little")
    assert t.read_rows(bytes(image), 1)[0][0] == 1.0
    assert t.read_rows(bytes(image), 0)[0][0] == 0.0
