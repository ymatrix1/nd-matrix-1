import struct

import sample_slot_fade_check as c


def word(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def row(pc: int, slot: int, offset: int, value: int) -> str:
    return f"0 {pc:x} {c.BASE + slot * c.STRIDE + offset:x} {value:x}\n"


def ramp(a: float, b: float) -> list[float]:
    """The frames after `a`, moving as the SY gain words do."""
    out = [a + (b - a) * c.RAMP_PER_FRAME * k for k in range(1, c.RAMP_FRAMES)]
    return out + [b]


def legato_rows() -> str:
    """Two slots: note on, a change to slot 1 and back."""
    frames = 1200
    gains = [[0.0] * frames, [0.0] * frames]
    gains[0][10:300] = [50.0] * 290
    gains[0][300:516], gains[1][300:516] = ramp(50.0, 0.0), ramp(0.0, 100.0)
    gains[1][516:600] = [100.0] * 84
    gains[0][600:816], gains[1][600:816] = ramp(0.0, 50.0), ramp(100.0, 0.0)
    gains[0][816:] = [50.0] * (frames - 816)
    out = []
    for n in range(frames):
        for slot in range(4):
            if slot < 2:
                out.append(row(c.GAIN_PC, slot, c.GAIN_LEFT, word(gains[slot][n])))
            step = 0 if n < 10 else 0x19DA360 if slot == 0 else c.UNITY_STEP
            out.append(row(c.STEP_PC, slot, c.STEP, step))
    return "".join(out)


def test_series_keeps_the_words_of_one_pc_and_offset_per_slot():
    rows = row(c.GAIN_PC, 1, c.GAIN_LEFT, 7) + row(c.STEP_PC, 1, c.GAIN_LEFT, 8)
    assert c.series(rows, c.GAIN_PC, c.GAIN_LEFT) == [[], [7], [], []]


def test_ramps_skip_jumps_and_split_on_a_change_of_direction():
    gain = [0.0, 0.0, 5.0, 5.0, 6.0, 7.0, 6.0, 5.0]
    assert c.ramps(gain, 1) == [(4, 2, 5.0, 7.0), (6, 2, 7.0, 5.0)]


def test_the_trace_of_the_firmware_shape_passes_every_line():
    verdicts = c.check_switch(legato_rows())
    assert len(verdicts) == 10
    assert all(ok for _, ok in verdicts), verdicts


def test_a_slower_ramp_is_not_the_firmware_shape():
    gain = [0.0] + [k / 431 for k in range(1, 432)]
    assert not c.linear(gain, c.ramps(gain, 1)[0])


def test_a_muted_slot_at_another_step_is_reported():
    assert c.idle_until_switch([0, 5, 5] + [c.UNITY_STEP] * 4, 1, 7)
    assert not c.idle_until_switch([0, c.UNITY_STEP, c.UNITY_STEP, 123], 1, 4)
    assert c.note_on([0, 0, 3]) == 2


def test_the_pan_pair_reads_word_8_first():
    def rows(a: tuple[float, float], b: tuple[float, float]) -> str:
        return "".join(
            row(c.GAIN_PC, slot, c.GAIN_LEFT, word(pair[0]))
            + row(c.GAIN_PC, slot, c.GAIN_RIGHT, word(pair[1]))
            for slot, pair in enumerate((a, b))
        )

    assert all(ok for _, ok in c.check_pan(rows((9.0, 4.0), (4.0, 9.0))))
    assert not all(ok for _, ok in c.check_pan(rows((4.0, 9.0), (9.0, 4.0))))
