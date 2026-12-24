"""Unit tests of `lle_flip_compare`."""

import lle_flip_compare as fl
import numpy as np


def row(level="12.0", colour="6.0", config="fw"):
    out = {"status": "ok", "config": config}
    out.update({f"dry_{k}": "0.0" for k in (*fl.METRICS, *fl.BANDS)})
    out.update(dry_level=level, dry_colour=colour)
    return out


def test_excess_counts_only_what_is_past_a_limit():
    total, gaps = fl.excess(row(), "dry", {"fw": 6.0})
    assert gaps["level"] == 6.0
    assert total == (6.0 / 3.0 - 1) + (6.0 / 4.0 - 1)
    assert fl.excess(row(level=""), "dry", {}) == (None, {})


def test_moves_leaves_out_what_the_oracle_cannot_judge():
    base = {"engines": "synth", "flags": "", "slug": "a", "x_dry_E": "0.00", "y_dry_E": "1.50"}
    rows = [
        base,
        base | {"slug": "b", "x_dry_E": "1.00", "y_dry_E": "0.00"},
        base | {"slug": "piano", "engines": "piano"},
        base | {"slug": "stand", "flags": "sample_stand_in"},
        base | {"slug": "silent", "y_dry_E": ""},
    ]
    m = fl.moves(rows, "x", "y")
    assert (m["judged"], m["worse"], m["severe"], m["better"]) == (2, ["a"], 1, 1)
    assert fl.unjudged("piano+synth", "piano_not_compared") == ""


def test_offset_finds_a_two_semitone_shift():
    rate = 43_402.0
    t = np.arange(int(rate * 0.24)) / rate

    def tone(f):
        return sum(np.sin(2 * np.pi * f * h * t) / h for h in (1, 2, 3, 4))

    a = fl.spectrum(tone(220 * 2 ** (2 / 12)), rate)
    b = fl.spectrum(tone(220), rate)
    cents, best, zero = fl.offset(a, b)
    assert abs(cents - 200) <= fl.STEP
    assert best > zero


def test_note_script_holds_the_census_times():
    assert fl.note_script(48) == ["1500:on:48:100", "9500:off:48"]


def test_table_takes_a_given_scale_over_the_medians():
    one = row(level="12.0") | {"engines": "synth", "flags": "", "fx": ""}
    one.update({f"wet_{k}": "0.0" for k in (*fl.METRICS, *fl.BANDS)})
    assert fl.table({"ref": {"a": one}})[0]["ref_dry_level"] == "0.0"
    assert fl.table({"ref": {"a": one}}, 10.0)[0]["ref_dry_level"] == "2.0"
