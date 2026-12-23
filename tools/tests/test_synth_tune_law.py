import synth_tune_law as law


def test_word_is_q8_24_semitones_of_coarse_plus_fine_cents():
    assert law.expected_word(12, 0) == 12 << 24
    assert law.expected_word(0, 50) == 1 << 23
    assert law.signed(law.expected_word(-24, -50)) == -(49 << 23)


def test_cases_cover_every_step_of_both_ids():
    cases = law.cases()
    assert {c for c, _ in cases} == set(range(-24, 25))
    assert {f for _, f in cases} == set(range(-50, 51))
    assert len(cases) == len(set(cases))
