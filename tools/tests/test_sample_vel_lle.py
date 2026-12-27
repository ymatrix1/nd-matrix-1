"""`sample_vel_lle`: the model of the velocity low-pass, on synthetic numbers."""

import cmath
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import sample_vel_lle as s  # noqa: E402

FULL = 0x7FFF_FFFF


def test_position_moves_from_the_floor_toward_open():
    points = (62, 74, 86)  # floors -2, 10, 22
    assert s.position(points, 60, 0) == 10  # table entry 64 = key 60 + 4
    assert s.position(points, 36, 0) == -2
    assert s.position(points, 60, 64 << 24) == 10 + 27
    assert s.position(points, 60, FULL) == 63
    assert s.position((127, 127, 127), 0, 0) == 63


def test_position_uses_the_entry_four_above_the_key():
    assert s.position((50, 74, 86), 36, 0) == -14
    # past the byte the floor wraps (10 + the saturated 127)
    assert s.position((0, 74, 127), 124, 0) == -64


def test_one_pole_and_the_critically_damped_block_share_the_magnitude():
    """`f = c`, `q = 2 - f` is a double pole at `1 - c`, like two one pole sections."""
    c = 0.2
    z = cmath.exp(-0.4j)
    pole = c / (1 - (1 - c) / z)
    state = [0.0, 0.0, 0.0, 0.0]
    poles, svf = (1.0, 1.0), (c, c - 2.0, 1.0, 0.0, 0.0)
    h = [s.step(1.0 if n == 0 else 0.0, poles, svf, state) for n in range(400)]
    got = sum(v * z ** (-n) for n, v in enumerate(h))
    assert math.isclose(abs(got), abs(pole) ** 2, rel_tol=1e-4)


def test_setup_follows_the_flag_bits():
    import random

    assert s.setup(2, 0.5, random.Random(1))[0] == (0.5, 1.0)
    assert s.setup(14, 0.5, random.Random(1))[0] == (0.5, 0.5)
    assert s.setup(1, 0.5, random.Random(1))[1] == (0.5, -1.5, 1.0, 0.0, 0.0)


def test_predicted_words_are_those_the_mode_writes():
    sty = bytearray(92)
    sty[4] = 5
    sty[85:88] = bytes((62, 74, 86))
    table = list(range(129))
    flag, words = s.predicted(bytes(sty), 60, 0, table)
    assert (flag, words) == (10, [74, None, None])


def test_sty_is_found_in_a_chunk_stream():
    chunk = b"\x00sty" + b"\0\0\0\0" + (3).to_bytes(4, "big") + b"abc"
    assert s.sty_of(bytes(0x3C) + chunk) == b"abc"
    assert s.sty_of(bytes(0x3C)) == b""
