import arm_program_switch as switch


def test_only_voice_words_count_and_the_last_write_wins():
    messages = [("PNO", 2, 0xC1DCD, 1), ("PNO", 2, 0xC1DCD, 2), ("PNO", 1, 0xB0162, 3)]
    assert switch.voice_words(messages) == {("PNO", 2, 0xC1DCD): 2}


def test_the_summary_tells_a_touched_voice_from_an_idle_slot():
    held = ("PNO", 2, 0xC1DCD)
    on = [(*held, 0x2B00CE00)]
    change = [("PNO", 2, 0xC1DCC, 0xCCE00)]
    off = [(*held, 0x2800CE00)]
    got = switch.summary(on, change, off)
    assert got == {"held": [held], "touched_by_change": [], "released": [held]}
