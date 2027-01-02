import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np
import synth_filter_layer_response as lr


def program() -> bytes:
    return bytes(sf.NS4P_SYNTH_OFFSET + 1000)


def filter_on_bit(index: int) -> int:
    return sf.NS4P_SYNTH_OFFSET * 8 + sf.SOUND_BASES[index] + sf.BY_NAME["filter_on"].offset


def test_solo_keeps_one_layer_and_sets_its_filter_switch():
    data = lp.with_levels(program(), {"synth_a": 90, "synth_b": 70, "piano_a": 60})
    out = lr.solo(data, 1, True)
    assert lp.get_bits(out, filter_on_bit(1), 1) == 1
    assert lp.level_of(out, "synth_b") == 70
    assert lp.level_of(out, "synth_a") == 0 and lp.level_of(out, "piano_a") == 0
    assert lp.get_bits(lr.solo(out, 1, False), filter_on_bit(1), 1) == 0


def test_only_sounding_oscillator_layers_with_a_filter_are_picked():
    data = lp.with_levels(program(), {"synth_a": 90, "synth_b": 70, "synth_c": 50})
    for index, osc in ((0, 1), (1, 0), (2, 1)):
        data = lp.set_bits(data, filter_on_bit(index), 1, 1)
        bit = sf.NS4P_SYNTH_OFFSET * 8 + sf.LAYER_BASES[index] + sf.BY_NAME["is_osc_mode"].offset
        data = lp.set_bits(data, bit, 1, osc)
    assert lr.filtered_layers(data) == [0, 2]
    assert lr.filtered_layers(lp.with_levels(data, {"synth_c": 0})) == [0]


def test_bands_put_a_tone_in_its_third_octave():
    rate = 48_000.0
    t = np.arange(int(0.5 * rate)) / rate
    x = np.sin(2 * np.pi * 1000.0 * t)
    b = lr.bands(np.stack([x, x], axis=1), rate)
    assert abs(lr.BANDS[int(np.argmax(b))] - 1000.0) < 20.0
    assert lr.bands(np.zeros((100, 2)), rate).max() <= -200.0


def test_response_error_ignores_the_source_and_counts_the_filter():
    off = np.array([0.0, -10.0, -20.0, -90.0])
    on = off + np.array([0.0, -6.0, -12.0, 0.0])
    # another source spectrum and level through the same filter: no error
    assert lr.response_error(on + 5, off + 5, on, off)[0] == 0.0
    error, level = lr.response_error(off, off, on, off)
    assert abs(error - np.sqrt((36 + 144) / 3)) < 1e-9
    assert level > 0.0
