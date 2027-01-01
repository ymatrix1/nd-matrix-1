"""Unit tests for tools/lle_piano_release_gaps.py (no firmware)."""

import json
from pathlib import Path

import lle_piano_release_gaps as gaps

DATA = Path(__file__).resolve().parents[2] / "docs/research/data/piano-release-slew-lle.json"


def table(**sides):
    """One program per key of each side: the same gap in every span."""
    names = next(iter(sides.values()))
    return {p: {s: dict.fromkeys(gaps.SPANS, v[p]) for s, v in sides.items()} for p in names}


def test_the_curve_gap_is_floored_and_read_over_its_span():
    a = [-10.0] * 10 + [-200.0] * 90
    b = [-20.0] * 10 + [-100.0] * 90
    assert gaps.curve_gap(a, b, (0, 100)) == 10.0
    assert gaps.curve_gap(a, b, (100, 300)) == 0.0


def test_a_table_holds_one_gap_per_span_and_skips_a_silent_row():
    curve = [-10.0] * 100
    rows = [
        {"program": "a", "lle_curve": curve, "curves": {"default": [-13.0] * 100}},
        {"program": "silent", "lle_curve": None, "curves": {"default": curve}},
    ]
    got = gaps.gap_table(rows, ["default"])
    assert got == {"a": {"default": dict.fromkeys(gaps.SPANS, 3.0)}}


def test_a_pair_is_read_against_its_own_base_and_the_union_takes_each_program_once():
    t = table(default={"a": 9.0, "b": 1.0}, shaped={"a": 2.0, "b": 1.0})
    t = {p: {**s, "keyup_rate_shaped": dict(s["shaped"])} for p, s in t.items()}
    # further than the shaped release in two spans, still closer than the default
    t["a"]["keyup_rate_shaped"].update({"0_180ms": 4.0, "100_300ms": 5.0})
    got = gaps.report(t)
    pair = got["shaped -> keyup_rate_shaped"]
    assert pair["further"] == [{"program": "a", "span": "100_300ms", "base": 2.0, "gap": 5.0}]
    assert (pair["spans"]["0_180ms"]["further"], pair["spans"]["300_600ms"]["further"]) == (1, 0)
    assert got["default -> keyup_rate_shaped"]["further"] == []
    assert got["default -> shaped"]["spans"]["0_180ms"]["closer"] == 1
    assert gaps.report({}) == {}


def test_a_run_is_written_as_the_data_file(tmp_path):
    curve = [-10.0] * 100
    run = {"rows": [{"program": "a", "lle_curve": curve, "curves": {"default": curve}}]}
    source, out = tmp_path / "run.json", tmp_path / "data.json"
    source.write_text(json.dumps(run))
    assert gaps.main([str(source), "--write", str(out)]) == 0
    assert gaps.unpack(json.loads(out.read_text())) == gaps.gap_table(run["rows"], ["default"])
    assert gaps.main([str(out)]) == 0


def test_the_committed_data_gives_the_reported_counts():
    got = gaps.report(gaps.unpack(json.loads(DATA.read_text())))

    def union(key):
        return len(got[key]["further"])

    def counts(key):
        return [(m["closer"], m["further"]) for m in got[key]["spans"].values()]

    assert got["default -> slew"]["spans"]["0_180ms"]["n"] == 154
    assert [union(f"default -> {s}") for s in ("slew", "release_time", "shaped", "both")] == [
        41,
        34,
        3,
        37,
    ]
    assert union("default -> keyup_rate") == 10
    assert counts("release_time -> keyup_rate_time") == [(5, 3), (25, 4), (31, 6)]
    assert counts("shaped -> keyup_rate_shaped") == [(2, 1), (3, 3), (13, 9)]
    assert (
        sum(
            "Clav" in r["program"] or "D6" in r["program"]
            for r in got["default -> slew"]["further"][:6]
        )
        == 6
    )
