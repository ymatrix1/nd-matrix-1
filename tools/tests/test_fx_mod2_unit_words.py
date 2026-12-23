"""Tests of `tools/fx_mod2_unit_words.py` on the committed captures."""

from __future__ import annotations

import struct

import fx_mod2_unit_words as m


def bits(v: float) -> int:
    return struct.unpack("<I", struct.pack("<f", v))[0]


def test_every_type_word_of_the_synth_unit_is_the_piano_one_at_twice_the_rate():
    words = m.type_words()
    classes = m.compare(words)
    assert set(classes.values()) == {"same", "double", "filter"}
    # CHOR: the delays; VIBE and CHOR variation: the two filter sections
    assert classes[(4, -31, 0)] == "double"
    assert [classes[(6, o, 0)] for o in (-19, -12)] == ["filter", "filter"]
    assert [classes[(5, o, 0)] for o in (9, 16)] == ["filter", "filter"]
    assert classes[(11, 17, 0)] == "filter"


def test_every_write_of_an_offset_is_compared():
    words = m.type_words()
    # the capture writes SPIN variation's c[-21] three times at one type change
    assert [n for ty, offset, n in words if (ty, offset) == (11, -21)] == [0, 1, 2]
    # no unit writes an offset more often than another, so no write goes unpaired
    for key, kinds in words.items():
        assert "synth" in kinds and "piano" in kinds, key


def test_every_law_sample_is_the_same_or_doubled():
    classes = m.compare(m.law_words())
    assert set(classes.values()) == {"same", "double"}
    # the CHOR delay targets, and the Ensemble words from amount 15
    assert classes[(4, "kFx2Amt", -30, 127)] == "double"
    assert classes[(8, "kFx2Amt", 2, 2)] == "same"
    assert classes[(8, "kFx2Amt", 2, 15)] == "double"


def test_the_filter_words_are_the_same_corners_at_both_rates():
    words = m.type_words()
    for ty, table in m.FILTERS.items():
        for offset, (role, hz) in table.items():
            for kind in ("synth", "piano"):
                have = m.number(words[(ty, offset, 0)][kind])
                assert abs(have - m.coefficient(role, hz, m.RATE[kind])) < 2e-6, (ty, offset, kind)


def test_organ_type_words_end_at_the_piano_ones_outside_the_ensemble():
    # the organ unit skips the zero the piano unit writes first at CHOR c[-30] and c[-29], so the
    # organ comparison is between the last writes
    last: dict = {}
    for (ty, offset, _), kinds in sorted(m.type_words().items()):
        for kind, word in kinds.items():
            last[(ty, offset, kind)] = word
    differing = {
        ty
        for (ty, offset, kind), word in last.items()
        if kind == "organ" and last.get((ty, offset, "piano"), word) != word
    }
    assert differing == {8, 9}


def test_classification_of_made_up_words():
    assert m.classify(4, 0, bits(70.0), bits(35.0)) == "double"
    assert m.classify(4, 0, bits(71.0), bits(35.0)) == "other"
    assert m.classify(6, -19, bits(0.5), bits(0.25)) == "double"
    assert m.classify(6, -19, bits(0.9), bits(0.8)) == "other"
    # negative integers, as the Spin offset word holds
    assert m.classify(11, 30, 0xFFFFFDA8, 0xFFFFFED4) == "double"
    assert m.number(0xFFFFFED4) == -300.0


def test_the_tool_reports_no_unexplained_word(capsys):
    assert m.main() == 0
    out = capsys.readouterr().out
    assert "type words: 111 pairs" in out and "other:" not in out
