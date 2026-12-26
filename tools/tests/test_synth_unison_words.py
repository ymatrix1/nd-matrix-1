"""Pure helpers of `tools/synth_unison_words.py` (no firmware)."""

import math
import struct
from types import SimpleNamespace

import synth_unison_words as u


def msg(chip, core, dm, word, path=1):
    return SimpleNamespace(chip=chip, core=core, path=path, dm_word=dm, word2=word)


def test_compose_lays_both_single_word_rows_over_the_base():
    table = {(2, 0, 0): {-32: 1, -31: 1}, (2, 3, 0): {-32: 2}, (2, 0, 3): {-31: 3}}
    assert u.compose(table, 2, 0) == {-32: 1, -31: 1}
    assert u.compose(table, 2, 3) == {-32: 2, -31: 3}


def test_mismatches_reports_changed_and_one_sided_words():
    assert u.mismatches({1: 1, 2: 2, 3: 3}, {1: 1, 2: 9, 4: 4}) == [2, 3, 4]


def test_summary_row_counts_words_and_mismatches():
    table = {(5, 0, 0): {0: 1}}
    row = u.summary_row(5, 0, 0, 0, {0: 1}, {0: 1}, table, other=2)
    assert (row["words"], row["changed_from_0"], row["other_changed"]) == (1, 0, 2)
    assert row["port_mismatch"] == ""
    assert u.summary_row(5, 0, 0, 0, {0: 7}, {0: 1}, table)["port_mismatch"] == "0"


def test_outside_drops_the_p_window_on_every_chip():
    messages = [msg("ORG", 2, 0xC169A, 1), msg("PNO", 2, 0xC169A, 2), msg("ORG", 1, 5, 3)]
    assert u.outside(messages) == {("ORG", 1, 1, 5): 3}
    assert u.changed_keys({"a": 1, "b": 2}, {"a": 1, "c": 3}) == 2


def test_copy_mismatches_compares_the_copies_with_org_core_2():
    block = {0: 7}
    same = [msg("ORG", 2, 0xC169A, 7), msg("PNO", 2, 0xC169A, 7)]
    assert u.copy_mismatches(same, block) == 0
    assert u.copy_mismatches([msg("ORG", 1, 0xC169A, 8)], block) == 1


def word(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def test_level_is_zero_when_the_weights_form_a_rotation():
    base = {16: word(0.25), -16: word(1.0), -15: word(1.0)}
    c, s_ = math.cos(math.pi / 8), math.sin(math.pi / 8)
    rows = {-16: word(c), -15: word(c), -13: word(s_), -14: word(s_)}
    table = {(2, 0, 0): base, (2, 1, 0): rows}
    assert abs(u.level_db(table, 2, 1)) < 1e-5


def test_levels_skip_multi_and_super():
    table = {(2, 0, 0): {16: word(0.25), -16: word(1.0)}}
    assert u.levels(table, [2, 16, 22]) == {1: [0.0], 2: [0.0], 3: [0.0]}
