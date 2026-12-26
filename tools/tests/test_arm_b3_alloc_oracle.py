"""Tests of the pure parts of `arm_b3_alloc_oracle`, without the firmware."""

from __future__ import annotations

import arm_b3_alloc_oracle as orc
import organ_b3_alloc as ob3
import organ_bass_alloc as oa


def test_drawbar_wheels_come_from_the_window_positions() -> None:
    code = bytearray(orc.KEY_TAPER + 4 * 128 * 9)
    code[orc.KEY_TAPER + 4 * (9 * 60 + 2)] = 77
    keys = orc.drawbar_keys(bytes(code), orc.POSITIONS.read_text())
    assert sorted(keys) == list(range(24, 109))
    assert all(len(partials) == 9 for partials in keys.values())
    # the 8' partial of MIDI key 60 is generator wheel 48: the ARM numbers wheels MIDI - 12
    assert (keys[60][2].wheel, keys[60][2].taper) == (48, 77)


def test_levels_follow_the_drawbar_curve_and_the_harmonic() -> None:
    assert orc.levels("800000043", "off") == [[127, 0, 0, 0, 0, 0, 0, 22, 13], [127, 0]]
    assert orc.levels("888888888", "third")[1] == [0, 127]


def test_events_add_velocities_and_repeat_for_a_seed() -> None:
    script = orc.events(3, 40, (36, 96))
    assert script == orc.events(3, 40, (36, 96))
    assert len(script) == 40
    assert all(1 <= v <= 127 for down, _, v, _ in script if down)
    assert all(v in (0, 64, 127) for down, _, v, _ in script if not down)


def test_only_window_and_gain_words_make_the_state() -> None:
    writes = [(oa.WINDOW[0], 1), (oa.WINDOW[1] + ob3.WORDS, 2), (oa.G_WORD[1], 3), (0x954E6, 4)]
    assert orc.state_after(writes, {}) == {oa.WINDOW[0]: 1, oa.G_WORD[1]: 3}
    assert orc.state_after([(oa.WINDOW[0], 0)], {oa.WINDOW[0]: 1}) == {}


def test_the_arguments_have_defaults() -> None:
    a = orc.parse_args(["code", "sram", "cache"])
    assert a.percussion == ["off", "second", "third"] and a.seeds == [1] and not a.golden
