import arm_tap_tempo as tap


def test_mean_bpm_averages_the_intervals_and_clamps() -> None:
    assert tap.mean_bpm((12000, 12000, 14400)) == 112.5
    assert tap.mean_bpm((3600, 3600, 3600)) == 240.0
    assert tap.mean_bpm((96000,)) == 30.0
    assert tap.mean_bpm((14400,) * 7 + (8000,) * 3) == 150.0


def test_bpm_of_takes_the_last_tempo_string() -> None:
    assert tap.bpm_of(["Master Clock", "120 bpm", "x", "144 bpm"]) == 144
    assert tap.bpm_of(["Master Clock"]) is None
    assert tap.bpm_of([]) is None


def test_every_case_expects_the_mean_of_its_intervals() -> None:
    for intervals, want in tap.CASES:
        assert abs(tap.mean_bpm(intervals) - want) <= 0.5
