import struct

import arm_farfisa_keys as afk
import ns4_inspect
import pytest


def word(value: float) -> int:
    return struct.unpack("<I", struct.pack("<f", value))[0]


def test_the_weight_law_on_the_first_words():
    assert [word(afk.weight(n)) for n in (1, 2, 3)] == [0x3CAAAA80, 0x3C924900, 0x3C800000]


def words(held: list[int], value: float, bias: float) -> dict[int, int]:
    out = {afk.BIAS_WORD: word(bias)}
    for key in held:
        for offset, last in afk.SUMS:
            if key <= last:
                out[afk.WEIGHT_BASE + key + offset] = word(value)
    return out


def test_check_accepts_the_law_and_refuses_the_one_key_weight_later():
    one = -0.0096
    two = one * 96 / 56
    wrong, error = afk.check([60, 64], [], words([60, 64], afk.weight(2), two), one)
    assert wrong == 0 and error < afk.BIAS_TOLERANCE
    wrong, error = afk.check([60, 64], [], words([60, 64], afk.weight(1), one), one)
    assert wrong == 8 and error > afk.BIAS_TOLERANCE


def test_check_wants_a_released_key_cleared_and_no_sum_past_its_last_key():
    one = -0.0096
    stale = words([60, 93], afk.weight(1), one)
    assert afk.check([93], [60], stale, one)[0] == 4
    assert afk.check([93], [], words([93], afk.weight(1), one), one) == (
        0,
        pytest.approx(0, abs=1e-6),
    )


def test_two_layers_copies_the_layer_record_and_enables_both():
    program = bytearray(48 + 820)
    program[93 + 144 // 8] = 0xA5
    out = afk.two_layers(bytes(program))
    organ = ns4_inspect.decode_organ_payload(out[93:228])
    assert out[93 + 392 // 8] == 0xA5
    assert organ["layer_a"]["enabled"] and organ["layer_b"]["enabled"]


def test_layer_b_is_checked_at_its_own_addresses():
    one = -0.0096
    b = {
        address + afk.LAYER_B_WEIGHT: value
        for address, value in words([60], afk.weight(1), one).items()
        if address != afk.BIAS_WORD
    }
    b[afk.BIAS_WORD + afk.LAYER_B_BIAS] = word(one)
    wrong, error = afk.check([60], [], b, one, layer=1)
    assert wrong == 0 and error < afk.BIAS_TOLERANCE
    assert afk.check([60], [], b, one, layer=0)[0] == 4
