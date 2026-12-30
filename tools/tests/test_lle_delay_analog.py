"""Tests of `tools/lle_delay_analog.py` on synthetic signals."""

import lle_delay_analog as lda
import numpy as np


def noise(n: int = 4000) -> np.ndarray:
    return np.random.default_rng(7).standard_normal((n, 2))


def test_the_latency_between_two_renders_is_found_in_both_directions():
    x = noise()
    late = np.concatenate([np.zeros((71, 2)), x])
    assert lda.lag_of(late, x) == 71
    assert lda.lag_of(x, late) == -71


def test_the_residual_is_relative_to_the_oracle_after_alignment():
    x = noise()
    late = np.concatenate([np.zeros((71, 2)), x])
    assert lda.residual_db(late, x) < -100.0
    assert abs(lda.residual_db(1.1 * late, x) - 20.0 * np.log10(0.1)) < 0.01
    assert lda.residual_db(x, np.zeros_like(x)) == 0.0


def test_only_the_delay_variants_of_a_split_are_kept():
    rows = [{"slug": "a.amp"}, {"slug": "a.dly"}, {"slug": "b.rvb"}]
    assert lda.delay_rows(rows) == [{"slug": "a.dly"}]


def test_a_program_moves_only_past_the_threshold():
    def row(slug, was, now):
        return {"slug": slug, "legacy_residual": was, "firmware_residual": now}

    rows = [row("up", "-20", "-18"), row("down", "-20", "-30"), row("same", "-20", "-20.4")]
    assert lda.verdict(rows) == {"better": ["down"], "worse": ["up"]}
