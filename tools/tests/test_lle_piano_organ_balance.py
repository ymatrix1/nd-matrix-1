import math
import struct

import lle_piano_organ_balance as bal
import numpy as np
import pytest


def test_the_tap_gain_is_the_two_bus_words_master_and_dac():
    assert bal.piano_tap_to_dac_db() == pytest.approx(20 * math.log10(2.85 * 0.3732), abs=1e-6)


def test_balance_error_is_native_minus_lle_of_organ_minus_piano():
    organ = [{"lle": -20.0, "default": -10.0, "chain": -21.0}]
    piano = [{"lle": -30.0, "default": -12.0, "chain": -38.0, "chain_fx1": -31.0}]
    out = bal.balance_errors(organ, piano)
    # LLE organ is +10 dB over the piano; native default +2, chain +17, chain + FX1 +10
    assert out["default+default"]["mean"] == pytest.approx(-8.0)
    assert out["chain+chain"]["mean"] == pytest.approx(7.0)
    assert out["chain+chain_fx1"]["mean_abs"] == pytest.approx(0.0)


def test_silent_rows_are_left_out():
    rows = [{"lle": None, "default": -1.0}, {"lle": -3.0, "default": -1.0}]
    assert bal.level_errors(rows, ("default",))["default"] == {"n": 1, "mean": 2.0, "sd": 0.0}
    assert bal.balance_errors([{"lle": None, "default": 0.0, "chain": 0.0}], []) == {}


def test_the_piano_entry_is_read_from_the_render_log():
    log = 'Sounds: ProgramSoundRefs { piano_a: Some("Piano/Grand/X 6.1.npno"), piano_b: None }'
    assert bal.piano_entry(log) == "Piano/Grand/X 6.1.npno"
    with pytest.raises(ValueError):
        bal.piano_entry("Sounds: ProgramSoundRefs { piano_a: None }")


def test_fresh_dir_drops_what_an_earlier_run_left(tmp_path):
    d = tmp_path / "program"
    (d / "wav100").mkdir(parents=True)
    (d / "wav100" / "old.wav").write_bytes(b"x")
    assert bal.fresh_dir(d) == d
    assert list(d.iterdir()) == []


def _wav(samples, rate=48_000):
    pcm = np.asarray(samples, dtype="<f4").tobytes()
    head = struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        36 + len(pcm),
        b"WAVE",
        b"fmt ",
        16,
        3,
        1,
        rate,
        rate * 4,
        4,
        32,
        b"data",
        len(pcm),
    )
    return head + pcm


def test_harmonic_gaps_read_a_flat_gain():
    t = np.arange(24_000) / 48_000
    tone = sum(np.sin(2 * np.pi * 261.6256 * k * t) / k for k in (1, 2, 3))
    # the LLE host word is half the DAC word; the native file is 6 dB under the DAC
    out = bal.harmonic_gaps(_wav(0.2 * tone), _wav(0.2 * tone))
    assert [line["harmonic"] for line in out] == [1, 2, 3]
    for line in out:
        assert line["native_minus_lle_db"] == pytest.approx(-6.0206, abs=1e-3)
    assert bal.harmonic_gaps(_wav(np.zeros(24_000)), _wav(tone)) == []


def test_piano_scene_counts_follow_the_section_bits_not_the_layer_flags():
    def prog(one, two):
        off = {"enabled": False}
        return {
            "global": {"section_enable_i": one, "section_enable_ii": two},
            "piano": {"layer_a": off, "layer_b": off},
        }

    # a piano section with no layer flag still plays layer A
    got = bal.piano_scene_counts([prog(3, 0), prog(4, 2), prog(5, 0)])
    assert got == {"programs": 3, "scene_i": 1, "scene_i_or_ii": 2}
