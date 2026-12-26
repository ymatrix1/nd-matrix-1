import arm_wah_ped as wah


def test_expected_words_are_the_rate_law_and_the_position_float() -> None:
    assert wah.expected_words(50) == (0x0CB200, 0x3EC80000)
    assert wah.expected_words(10) == (0x02B200, 0x3DA00000)


def test_step_ok_compares_both_words_and_accepts_silence_only_when_expected() -> None:
    rate, pos = wah.WORDS[0]
    seen = dict(zip((rate, pos), wah.expected_words(40), strict=True))
    assert wah.step_ok(seen, 0, 40)
    assert not wah.step_ok(seen, 0, 41)
    assert not wah.step_ok(seen, 0, None)
    assert wah.step_ok({}, 0, None)
    assert not wah.step_ok(seen, 3, 40)
