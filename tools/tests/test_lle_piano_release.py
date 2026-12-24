import lle_piano_release as rel
import numpy as np


def signal(after):
    """1 s at level 1 held, then `after` (one value per frame)."""
    x = np.ones((1000 + len(after), 2))
    x[1000:, :] = np.asarray(after)[:, None]
    return x


def test_the_shape_is_read_against_the_held_level():
    after = np.concatenate([np.full(100, 10.0), np.full(1000, 0.1)])
    got = rel.release_shape(signal(after), 1000, rate=1000)
    assert got["jump"] == 20.0
    assert got["100_300ms"] == -20.0
    assert got["600_1000ms"] == -20.0


def test_a_silent_tail_reads_the_floor_and_a_silent_note_is_dropped():
    got = rel.release_shape(signal(np.zeros(1100)), 1000, rate=1000)
    assert got["300_600ms"] == rel.FLOOR_DB
    assert rel.release_shape(np.zeros((2000, 2)), 1000, rate=1000) is None


def test_the_summary_takes_medians_and_counts_the_jumps():
    rows = [{"lle": {"jump": 10.0}}, {"lle": {"jump": 1.0}}, {"lle": None}]
    got = rel.summarize(rows, ["lle", "default"])
    assert got == {"lle": {"jump": 5.5, "n": 2, "jump_over_3db": 1}}
