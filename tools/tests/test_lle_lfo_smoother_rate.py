import lle_lfo_smoother_rate as rate


def report(count: int) -> str:
    lines = [f"  pc 0x127321: {count} stores of {a:#x}..={a:#x}" for a in rate.OUTPUTS]
    lines.append("  pc 0x127446: 99 stores of 0xc1e3a..=0xc1e3b")
    return "\n".join(["rwatch org2:0xc1e34+12: 7 load sites", *lines])


def test_the_watched_words_are_the_float_outputs_of_three_lfos():
    assert rate.OUTPUTS == (0xC1E34, 0xC1E35, 0xC1E3E, 0xC1E3F, 0xC1E48, 0xC1E49)
    assert rate.WINDOW == (0xC1E34, 22)


def test_only_the_watched_words_are_counted():
    counts = rate.stores(report(5))
    assert set(counts) == set(rate.OUTPUTS)
    assert set(counts.values()) == {5}


def test_the_rate_is_the_difference_of_two_lengths():
    seconds = (rate.TICKS[1] - rate.TICKS[0]) / rate.TICK_HZ
    extra = round(rate.SY_FRAME_HZ / 2 * seconds)
    measured = rate.rates(rate.stores(report(2_000)), rate.stores(report(2_000 + extra)))
    assert rate.every_other_frame(measured)
    assert not rate.every_other_frame({a: r * 2 for a, r in measured.items()})
    assert not rate.every_other_frame({a: r / 3 for a, r in measured.items()})
