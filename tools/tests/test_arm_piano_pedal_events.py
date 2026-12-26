import arm_piano_pedal_events as pe


def test_silent_values():
    for value in (0, 22, 64, 85, 105, 127):
        assert pe.events(value) == []


def test_press_and_release_ramps():
    assert pe.events(1) == [(10, False, 64), (16, False, 64)]
    assert pe.events(2) == [(10, False, 64), (14, True, 38), (16, False, 64)]
    assert pe.events(24) == [(10, True, 38)]
    assert pe.events(63) == [(16, True, 0)]
    assert pe.events(65) == [(11, True, 38)]
    assert pe.events(126) == [(13, True, 0)]


def test_stops():
    assert pe.events(23) == [(11, False, 64)]
    assert pe.events(106) == [(13, False, 64)]
