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


def test_the_curve_gap_is_floored_and_read_over_its_span():
    a = [0.0] * 10 + [-80.0] * 90
    b = [-10.0] * 10 + [-100.0] * 90
    assert rel.curve_gap(a, b, (0, 100)) == 10.0
    assert rel.curve_gap(a, b, (100, 300)) == 0.0
    curve = rel.release_curve(signal(np.full(1100, 0.1)), 1000, rate=1000)
    assert curve[0] == -20.0 and len(curve) == 100
    assert rel.release_curve(np.zeros((3000, 2)), 1000, rate=1000) is None


def test_the_onset_reads_the_rise_and_the_held_level():
    x = np.zeros((1000, 2))
    x[:, :] = np.minimum(np.arange(1000) / 100.0, 1.0)[:, None]
    got = rel.onset(x, 0, 1000, rate=1000)
    assert got["rise_ms"] == 80.0
    assert rel.onset(np.zeros((1000, 2)), 0, 1000, rate=1000) is None


def test_variants_are_counted_against_the_default_and_the_level_median_is_removed():
    lle = [-20.0] * 100
    row = {
        "program": "a",
        "lle_curve": lle,
        "curves": {"default": [-30.0] * 100, "near": lle, "far": [-40.0] * 100},
    }
    got = rel.compare([row], ["default", "near", "far"])["0_180ms"]
    assert got["near"] == {"median": 0.0, "mean": 0.0, "closer": 1, "further": 0, "n": 1}
    assert got["far"]["further"] == 1
    assert rel.compare([], ["default"]) == {}
    held = [("a", -30.0), ("b", -28.0), ("c", -20.0)]
    rows = [
        {"program": p, "onsets": {"lle": {"held_db": -30.0}, "default": {"held_db": d}}}
        for p, d in held
    ]
    assert rel.level_gaps(rows) == {"a": -2.0, "b": 0.0, "c": 8.0}


def test_mixed_entries_are_measured_only_when_asked() -> None:
    solo = {"engines": ["piano"], "piano_layer": "A", "piano_one_of_two": False}
    mixed = solo | {"engines": ["piano", "synth"]}
    assert rel.selected(solo, False) and not rel.selected(mixed, False)
    assert rel.selected(mixed, True) and not rel.selected(solo | {"engines": ["synth"]}, True)
    assert not rel.selected(solo | {"error": "x"}, True)


def test_the_held_curve_and_its_report() -> None:
    x = np.ones((3000, 2))
    x[1000:, :] = 0.1
    curve = rel.decay_curve(x, 0, 3000, rate=1000)
    assert curve[0] == 0.0 and curve[-1] == -20.0 and len(curve) == 29
    assert rel.decay_curve(np.zeros((3000, 2)), 0, 3000, rate=1000) is None
    assert rel.decay_gap([0.0, -80.0], [0.0, -100.0, -5.0]) == 0.0
    row = {"lle": [0.0, -10.0], "default": [0.0, -10.0], "far": [0.0, -30.0]}
    got = rel.held_report([row], ["default", "far"])
    assert got["default"]["within_0.5db"] == 1 and got["far"]["further"] == 1
    assert rel.held_report([], ["default"]) == {}


def test_the_ablation_goes_to_every_native_variant_and_slew_is_one():
    assert rel.native_flags(["--x"], "pianosolo") == ["--x", "--ablate", "pianosolo"]
    assert rel.native_flags(["--x"], None) == ["--x"]
    assert rel.SETS["slew"] == ["--piano-slew-fw"]
