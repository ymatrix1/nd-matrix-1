"""Pure helpers of `tools/sy_key_series.py` (no firmware)."""

import sy_key_series as s


def test_parse_msgs_reads_pass_address_and_value():
    text = "--msg 1357:0x92414=0x1c0794\nnoise\n--msg 1358:0x921a6=0x3c74da00\n"
    assert s.parse_msgs(text) == [(1357, 0x92414, 0x1C0794), (1358, 0x921A6, 0x3C74DA00)]


def test_added_is_a_multiset_difference_in_order():
    assert s.added([1, 2, 2, 3], [2, 1]) == [2, 3]


def test_voice_of_splits_the_record_and_leaves_globals_blank():
    assert s.voice_of(0x92414) == ("0", "0x14")
    assert s.voice_of(0x92400 + 0x38 * 2 + 0x3B) == ("2", "0x3b")
    assert s.voice_of(0x921A6) == ("", "")


def test_rows_name_states_and_count_passes_from_the_first_message():
    rows = s.rows_for("P", "held", [(10, 0x92414, 0x1C07CD), (21, 0x92416, 1)])
    assert [r["rel_pass"] for r in rows] == ["0", "11"]
    assert [r["state"] for r in rows] == ["prepare", ""]
    assert s.rows_for("P", "held", []) == []


def test_every_script_stays_inside_the_run():
    for events in s.SCRIPTS.values():
        assert all(int(e.split()[1].split(":")[0]) < s.TICKS for e in events)
