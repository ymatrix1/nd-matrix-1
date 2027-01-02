"""Variant list of `tools/synth_filter_variants.py` (no firmware, no renders)."""

import lle_census_variants as cv
import synth_filter_variants as s


def test_the_variants_are_the_two_laws_and_their_pair():
    assert s.VARIANTS["synth-filter-law-and-env"] == s.LEGACY + s.LAW + s.ENV
    assert len(s.VARIANTS) == 3
    assert all(cv.engines_of(name) == {"synth", "sample"} for name in s.VARIANTS)


def test_main_registers_the_variants_and_selects_only_them(monkeypatch):
    seen = {}
    monkeypatch.setattr(cv, "SWITCHES", {})
    monkeypatch.setattr(cv, "main", lambda argv: seen.setdefault("argv", argv) and 0)
    assert s.main(["--work", "W"]) == 0
    assert seen["argv"].count("--only") == len(s.VARIANTS)
    assert set(cv.SWITCHES) == set(s.VARIANTS)
