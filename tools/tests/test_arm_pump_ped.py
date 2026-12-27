import arm_pump_ped as pump


def test_each_press_writes_the_next_counter_and_nothing_else_writes() -> None:
    assert pump.expected_counters(pump.STEPS) == [None, 1, None, None, 2, None, None, 3]


def test_the_steps_press_exactly_on_a_rise_to_64() -> None:
    last = 0
    for value, press in pump.STEPS:
        assert press == (last < 64 <= value)
        last = value
