import synth_shape_knob as law


def test_the_knob_message_is_the_arm_edit_word():
    assert law.knob_message(0) == (0, 0x2EE, 0xBF000000)
    assert law.knob_message(127) == (0, 0x2EE, 0x3F000000)
    assert abs(law.value(law.knob_message(64)[2]) - (64 / 127 - 0.5)) < 1e-7


def test_error_is_the_worst_of_the_two_words():
    assert law.error(127, 1.0, 1.0) == 0.0
    assert abs(law.error(0, 0.25, 0.5) - 0.5) < 1e-9
