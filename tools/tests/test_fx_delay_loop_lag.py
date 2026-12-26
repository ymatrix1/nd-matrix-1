import fx_delay_loop_lag as lag


def test_the_lag_is_counted_in_blocks_across_calls():
    silent = [0.0] * 4
    tap = [0.5, -0.5, 0.25, -0.25]
    # two blocks a call: the taps of block 0 are sent by block 1 of the same call
    assert lag.lag_blocks([tap + silent, silent * 2], [silent + tap, silent * 2]) == 1
    # one block a call: the next call sends them
    assert lag.lag_blocks([tap, silent], [silent, tap]) == 1
    assert lag.lag_blocks([tap, silent], [tap, silent]) == 0


def test_no_lag_without_the_same_block():
    tap = [1.0, 1.0, 1.0, 1.0]
    silent = [0.0] * 4
    assert lag.lag_blocks([silent], [tap]) is None
    assert lag.lag_blocks([tap], [silent]) is None
    assert lag.lag_blocks([tap, silent], [silent, [2.0] * 4]) is None


def test_the_ring_is_filled_for_the_first_call_only():
    args = lag.probe_args("organ")
    ring = lag.RING["organ"][0]
    assert any(a.startswith(f"0:{ring:#x}=") for a in args)
    assert f"1:{ring:#x}=0x0" in args and f"2:{ring:#x}=0x0" in args
