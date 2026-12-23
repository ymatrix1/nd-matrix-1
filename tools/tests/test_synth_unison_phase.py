"""Unit tests for tools/synth_unison_phase.py."""

import pytest
import synth_unison_phase as sup


def doc():
    layer = {"raw": {"osc_env_idx": [1, 2, 3]}, "filter_on": True}
    return {"synth": {"layer_a": layer, "fx_a": {"reverb_enabled": True}}}


def test_edit_program_makes_a_plain_oscillator_and_leaves_the_source():
    source = doc()
    out = sup.edit_program(source, 3, "Pulse", 1)
    layer = out["synth"]["layer_a"]
    assert (layer["osc_category"], layer["osc_wave"], layer["unison"]) == (0, 3, 1)
    assert not layer["filter_on"] and not out["synth"]["fx_a"]["reverb_enabled"]
    assert layer["raw"]["osc_env_idx"] == [0, 0, 0]
    assert source == doc()


def test_envelope_starts_at_the_onset():
    np = pytest.importorskip("numpy")
    sr = 1000
    x = np.concatenate([np.zeros(100), np.full(sr, 0.5)])
    env = sup.envelope(x, sr)
    assert len(env) == sup.POINTS
    assert np.allclose(env, 10 * np.log10(0.25))


def test_envelope_rejects_a_short_render():
    np = pytest.importorskip("numpy")
    with pytest.raises(ValueError):
        sup.envelope(np.ones(10), 1000)
