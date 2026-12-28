import argparse
import struct

import arm_piano_resonance_voices as rv
import pytest


def test_struck_position_matches_the_requests():
    # T 200, 78, 27, 0 are velocities 1, 64, 100, 127.
    assert [rv.struck_position(t) for t in (200, 78, 27, 0)] == [209, 127, 93, 75]


def test_gains():
    assert rv.held_gain(416) == 0.25 * (52 / 127) ** 2
    unity = rv.UNITY
    assert rv.struck_gain([(unity, 60)], 0) == 3 / 16
    assert abs(rv.struck_gain([(unity, 60)] * 4, 0) - 2 * 3 / 16) < 1e-12
    assert abs(rv.struck_gain([(unity, 80)], -5) - 3 / 16) < 1e-12


def test_expected_voices():
    intervals = {-12: (0, rv.UNITY), 12: (1, rv.UNITY)}
    partials = [0, 12] + [0] * 9
    got = rv.expected([48, 72, 95], 60, intervals, partials, 89, 0, 416)
    assert [k for k, _ in got] == [48, 60, 72]
    assert rv.expected([60], 60, intervals, partials, 89, 0, 416) == []
    # Above both the struck key and key 64: only the partial's voice.
    assert [k for k, _ in rv.expected([76], 64, intervals, partials, 89, 0, 416)] == [76]


def test_tables_and_compare():
    code = bytearray(rv.PARTIALS_AT + 16 * rv.PARTIALS)
    struct.pack_into("<iiI", code, rv.INTERVALS_AT, -12, 0, 7)
    struct.pack_into("<i", code, rv.PARTIALS_AT + 16, 12)
    intervals, partials = rv.tables(bytes(code))
    assert intervals[-12] == (0, 7) and partials[1] == 12
    assert rv.compare([(1, 0.5)], [(1, 0.500001)])
    assert not rv.compare([(1, 0.5)], [(2, 0.5)])
    assert not rv.compare([(1, 0.5)], [])


def test_level_word_takes_hex_and_refuses_more_than_32_bits():
    assert rv.level_word("0x009C009C") == rv.QUIET_WORD
    assert rv.level_word("0") == 0
    with pytest.raises(argparse.ArgumentTypeError):
        rv.level_word("0x100000000")


def test_release_moves_only_the_changed_voices():
    intervals = {-12: (0, rv.UNITY), 12: (1, rv.UNITY)}
    partials = [0, 12] + [0] * 9
    before = rv.partial_gains([48, 72], 60, intervals, partials, 89, 0)
    assert sorted(before) == [60, 72]
    after = rv.partial_gains([48], 60, intervals, partials, 89, 0)
    assert rv.release_writes(before, after) == {72: 0.0}
    assert rv.release_writes(before, before) == {}


def test_lifted_strikes_and_their_decay():
    events = [(48, True), (72, True), (48, False), (67, True), (72, True)]
    assert rv.lifted(events, [36]) == [
        (48, [36], [36]),
        (67, [36, 72], [36, 72]),
        (72, [36, 72, 67], [36, 72, 67]),
    ]
    # 48 is let go after 72's strike and pressed again: 72 does not keep it.
    again = rv.lifted([(72, True), (48, False), (48, True)], [48])
    assert again == [(72, [48], []), (48, [72], [72])]
    # The ARM run: 1005 ms of waiting.
    assert abs(rv.decayed(912_838, 0x7FFF8B, 1005) - 840_877) < 2


def test_a_struck_key_release_moves_nothing():
    intervals = {-12: (0, rv.UNITY)}
    partials = [0] * 11
    law = (60, intervals, partials, 89, 0)
    assert rv.release_writes(rv.partial_gains([48], *law), rv.partial_gains([48], *law)) == {}
    # The pedal and release scenarios only let go keys that are down.
    for _, held, strike, order in rv.PEDAL_SCENARIOS:
        assert set(order) <= {*held, strike}
