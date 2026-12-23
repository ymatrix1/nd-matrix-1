import synth_osc_ctrl_law as law


def test_the_knob_alone_is_knob_over_127():
    for knob in (0, 32, 64, 127):
        s5, s17, s19 = law.control_words(knob, 0.0, 0.0, 0.0)
        assert abs(s5 - knob / 127) < 1e-12
        assert s17 == s5
        assert s19 == 0.0


def test_the_words_follow_the_oracle_values():
    # `(knob, depth word, env level, lfo)` of the probe cases and the words read in the oracle
    s5, _, s19 = law.control_words(64, 0.25, 0.0, 0.99999)
    assert abs(s5 - 0.75393) < 1e-5 and abs(s19 - 0.25) < 1e-5
    s5, s17, s19 = law.control_words(32, 0.0, 0.00357, 0.0)
    assert abs(s5 - 0.25554) < 1e-5 and abs(s17 - 0.25197) < 1e-5 and abs(s19 - 0.00357) < 1e-5


def test_clipping_and_the_flag():
    assert law.control_words(127, 1.0, 1.0, 2.0) == (1.0, 1.0, 1.0)
    # the Env To Pitch flag word 0 removes the envelope from the control words
    assert law.control_words(10, 0.0, 0.5, 0.0, flag=0.0)[2] == 0.0


def test_messages_carry_the_arm_words():
    msgs = {a: w for _, a, w in law.messages(64, 0.25, -0.5)}
    assert law.value(msgs[law.MSG_KNOB]) == law.value(law.bits(-0.5 + 64 / 127))
    assert law.value(msgs[law.MSG_DEPTH]) == 0.25
    assert law.value(msgs[law.MSG_ENV_AMT]) == -0.5
    assert [msgs[a] for a in law.MSG_OSC_ADR] == list(law.FAST_ADR)


def test_errors_are_zero_for_the_law_itself():
    got = dict(zip(("s5", "s17", "s19"), law.control_words(100, 0.0, 0.4, 0.0), strict=True))
    got.update(lfo=0.0, env=0.4)
    assert law.errors((100, 0.0, 0.4, 0.0), got) == [0.0, 0.0, 0.0]


def test_a_negative_amount_reads_the_rest_of_the_envelope():
    level = 0.00947 / 0.5
    assert abs(law.envelope_term(0.5, level) - 0.00947) < 1e-5
    assert abs(law.envelope_term(-0.5, level) - 0.49053) < 1e-5
    assert law.envelope_term(-0.5, 0.0) == 0.5 and law.envelope_term(-0.5, 1.0) == 0.0


def test_velocity_scales_the_whole_term():
    assert law.envelope_term(-0.5, 0.0, key_byte=64) == 0.25
    assert law.envelope_term(-0.5, 0.0, key_byte=127) == 0.5
    assert law.envelope_term(0.5, 1.0, key_byte=64) == 0.25


def test_envelope_messages_route_the_amount_by_velocity():
    plain = {a: law.value(w) for _, a, w in law.envelope_messages(-0.5, False)}
    assert plain[law.MSG_ENV_AMT] == -0.5 and plain[law.MSG_ENV_REST] == -1.0
    assert law.MSG_ENV_AMT_VEL not in plain
    vel = {a: law.value(w) for _, a, w in law.envelope_messages(-0.5, True)}
    assert vel[law.MSG_ENV_AMT] == 0.0 and vel[law.MSG_ENV_AMT_VEL] == -0.5
    words = [w for _, a, w in law.envelope_messages(0.5, False) if a in law.MSG_OSC_ADR]
    assert words == list(law.SLOW_ADR)


def test_the_key_word_carries_0x80_plus_g():
    # the captured ARM word of velocity 100 has `g = 98` in byte 1
    assert law.key_word(98) == 0x0B00E200
    assert law.key_word(64) == 0x0B00C000
    assert law.key_word(None) == law.key_word(127) == 0x0B00FF00
