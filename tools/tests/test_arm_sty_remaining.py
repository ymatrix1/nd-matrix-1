import arm_sty_remaining as sr


def test_diff_words_reports_changed_and_missing():
    before = {0x10: 1, 0x20: 2}
    after = {0x10: 1, 0x20: 9, 0x30: 7}
    assert sr.diff_words(before, after) == {0x20: (2, 9), 0x30: (-1, 7)}
    assert sr.diff_words(before, before) == {}


def test_ext_gate_requires_both_94_nonzero_and_95_eq_1():
    assert sr.ext_gate_active(1, 1)
    assert not sr.ext_gate_active(0, 1)
    assert not sr.ext_gate_active(1, 0)
    assert not sr.ext_gate_active(1, 2)
    assert not sr.ext_gate_active(1, 255)


def test_expected_rel0_word_matches_apply_shift():
    assert sr.expected_rel0_word(53) == 0xF5000000
    assert sr.expected_rel0_word(64) == 0x00000000
    assert sr.expected_rel0_word(100) == 0x24000000


def test_field_result_csv_format():
    row = sr.FieldResult(
        kind="apply_probe",
        sample_len=92,
        sty_byte="3=0",
        struct_offset=sr.STRUCT_AMP_VEL,
        object_offset=0x160,
        read_by_apply=0,
        read_by_bind_or_senders=0,
        apply_diffs=0,
        note="unchanged",
    )
    assert row.to_csv() == "apply_probe,92,3=0,0x64,0x160,0,0,0,unchanged"
