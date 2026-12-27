import arm_midi_cc_laws as cc


def test_knob_law_samples_of_the_run():
    assert [cc.knob(v, -60, 60) for v in (0, 2, 3, 63, 64, 127)] == [-60, -59, -58, -1, 0, 60]
    assert [cc.knob(v, 0, 50) for v in (2, 3, 63, 127)] == [0, 1, 25, 50]
    assert cc.law_errors([cc.knob(v, 0, 127) for v in range(128)], 0, 127) == []
    assert cc.law_errors([0, 0, 9], 0, 127) == [1, 2]


def test_balance_is_unity_at_the_centre():
    assert cc.balance(64) == (1.0, 1.0)
    assert cc.balance(0) == (1.0, 0.0)
    assert cc.balance(127) == (0.0, 1.0)


def test_balance_error_picks_the_side_of_each_word():
    words = [{1: 2.0 * cc.balance(v)[0], 2: 2.0 * cc.balance(v)[1]} for v in range(128)]
    assert cc.balance_error(words) == 0.0
    words[10][2] += 0.5
    assert cc.balance_error(words) == 0.5


def test_words_decode_signed_and_float():
    assert cc.signed(0xFFFFFFC4) == -60
    assert cc.as_float(0x3E800000) == 0.25


def test_param_names_cover_the_laws():
    names = cc.param_names(cc.PARAMS_CSV)
    assert [names[i] for i, _, _ in cc.LAWS.values()] == [
        "Edt_Syn_kVibRate",
        "Edt_Syn_kVibAmt",
        "Edt_Syn_kOscEnvAmt",
    ]
