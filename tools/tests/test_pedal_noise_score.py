import numpy as np
import pedal_noise_score as scoring
import pytest

RATE = 8000


def stereo(seed=1):
    x = np.random.default_rng(seed).standard_normal((RATE, 2)) * 0.1
    return x * 10 ** (-3 * np.arange(RATE) / RATE)[:, None]


def test_a_shifted_copy_scores_as_itself():
    a = stereo()
    late = np.concatenate([np.zeros((7, 2)), a])
    for channel in scoring.score(a, late, RATE).values():
        assert channel["third_mean"] < 0.1 and channel["env_first"] < 0.1
        assert channel["residual"] < -60
        assert channel["stft"] < 0.1


def test_half_the_level_is_six_decibels():
    a = stereo()
    out = scoring.score(a, a * 0.5, RATE)["mid"]
    assert out["third_mean"] == pytest.approx(6.02, abs=0.05)
    assert out["env_rest"] == pytest.approx(6.02, abs=0.05)
    assert out["residual"] == pytest.approx(-6.02, abs=0.05)
    assert "third octave" in scoring.line("x", {"mid": out})


def test_other_noise_is_further_than_itself():
    out = scoring.score(stereo(1), stereo(2), RATE)["side"]
    assert out["residual"] > 0 and out["stft"] > 3
