import arm_piano_string_res_level as lv


def test_level_words():
    assert lv.level_word(0) == 1 << 23
    assert lv.level_word(-6) == 4204263
    assert lv.level_word(6) == 16737473


def test_struck_gain_matches_arm_results():
    unity = 1 << 23
    assert lv.struck_gain([unity], unity) == 1572864
    assert lv.struck_gain([5872025, 2516582], 4204263) == 557411
    assert lv.struck_gain([unity] * 8, 16737473) == 0x7FFFFF
    assert lv.struck_gain([], unity) == 0
