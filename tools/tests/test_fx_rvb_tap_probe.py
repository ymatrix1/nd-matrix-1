"""Unit tests for tools/fx_rvb_tap_probe.py."""

import collections
import csv
import struct
from pathlib import Path
from types import SimpleNamespace

import fx_rvb_tap_probe as tp


def test_pre_type_is_never_the_type_under_test():
    assert all(tp.pre_type(t) != t for t in range(2, 12))


def test_the_fields_are_the_values_the_unit_constructor_installs():
    assert (tp.RING_A, tp.RING_B) == (0xC44, 0x5000 << 1)


def test_last_message_to_an_address_wins():
    msgs = [
        SimpleNamespace(core=2, dm_word=5, word2=1),
        SimpleNamespace(core=2, dm_word=5, word2=2),
    ]
    assert tp.last_words(msgs) == {(2, 5): 2}


def test_scaled_entry_scales_the_table_value_of_one_size_index():
    offset = tp.SIZE_TABLE - tp.CODE_BASE
    code = bytes(offset) + struct.pack("<2f", 0.5, 1.5)
    assert tp.scaled_entry(code, 1, 2.0) == struct.unpack("<I", struct.pack("<f", 3.0))[0]
    assert tp.scaled_entry(code, 0, 1.0) == struct.unpack("<I", struct.pack("<f", 0.5))[0]


def test_diff_words_reports_changed_and_missing_addresses():
    assert tp.diff_words({1: 1, 2: 2}, {1: 1, 2: 3, 4: 4}) == {2: (2, 3), 4: (None, 4)}


def test_committed_probe_csv_holds_ten_types_with_three_colours():
    rows = {
        c: tp.read_rows(
            tp.Path(__file__).parents[2] / "docs/research/data/fx-reverb-tapprobe.csv", c
        )
        for c in (0, 1, 2)
    }
    assert all(sorted(r) == list(range(2, 12)) for r in rows.values())


def test_probe_block_has_real_taps_not_the_saturated_harness_block():
    path = tp.Path(__file__).parents[2] / "docs/research/data/fx-reverb-tapprobe.csv"
    block = tp.read_rows(path)
    for words in block.values():
        taps = [words[a] for a in range(tp.TAP_RANGE[0], tp.TAP_RANGE[1])]
        assert 0x80000000 not in taps and 0x7FFFFFFE not in taps


def test_committed_lines_csv_holds_the_tap_block_of_ten_types_with_three_colours():
    path = Path(__file__).resolve().parents[2] / "docs/research/data/fx-reverb-tapprobe-lines.csv"
    with open(path, newline="") as f:
        rows = [r for r in csv.DictReader(f) if 0x94384 <= int(r["dm_word"], 16) <= 0x943AD]
    seen = collections.Counter((int(r["type"]), int(r["color"])) for r in rows)
    assert seen == {(t, c): 41 for t in range(2, 12) for c in range(3)}
