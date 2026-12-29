import struct

import arm_farfisa_keys as afk


def word(value: float) -> int:
    return struct.unpack("<I", struct.pack("<f", value))[0]


def test_the_weight_law_on_the_first_words():
    assert [word(afk.weight(n)) for n in (1, 2, 3)] == [0x3CAAAA80, 0x3C924900, 0x3C800000]


def test_check_accepts_the_law_and_refuses_the_one_key_weight_later():
    one = -0.0096
    assert afk.check(2, word(afk.weight(2)), word(one * 96 / 56), one)[0]
    exact, error = afk.check(2, word(afk.weight(1)), word(one), one)
    assert not exact and error > afk.BIAS_TOLERANCE
    assert afk.check(2, word(afk.weight(2)), word(one * 96 / 56), one)[1] < afk.BIAS_TOLERANCE
