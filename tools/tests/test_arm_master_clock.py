"""Unit tests for tools/arm_master_clock.py (the models; no firmware needed)."""

import arm_master_clock as mc
import pytest


def test_a_steady_clock_keeps_the_boot_average():
    model = mc.Estimator()
    assert [model.tick(500) for _ in range(12)] == [500.0] * 12


def test_the_median_drops_one_outlier_and_then_follows():
    model = mc.Estimator()
    for _ in range(12):
        model.tick(500)
    assert model.tick(600) == pytest.approx(500.0)
    assert model.tick(600) == pytest.approx(504.0)


def test_eight_steady_clocks_snap_and_out_of_range_is_ignored():
    model = mc.Estimator()
    out = [model.tick(1000) for _ in range(10)]
    assert out[8] == 1000.0 and out[7] < 1000.0
    assert model.tick(150) == model.tick(2500) == 1000.0


def test_the_intervals_are_repeatable_and_leave_the_range():
    assert mc.intervals() == mc.intervals()
    assert any(t < 151 or t > 2499 for t in mc.intervals())


def test_soft_needs_a_beat_and_an_external_clock_blocks():
    assert not mc.restarts(mc.OFF, 0, 4 * mc.BEAT)
    assert not mc.restarts(mc.SOFT, mc.BEAT, 2 * mc.BEAT - 1)
    assert mc.restarts(mc.SOFT, mc.BEAT, 2 * mc.BEAT)
    assert mc.restarts(mc.SOFT, 2 * mc.BEAT, mc.BEAT)
    assert mc.restarts(mc.HARD, 0, 0)
    assert not mc.restarts(mc.HARD, 0, 0, external=True)
