import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np
import synth_sample_unison_level as su


def program() -> bytes:
    return bytes(sf.NS4P_SYNTH_OFFSET + 1000)


def unison_of(data: bytes, index: int) -> int:
    return sf.read_layer_fields(sf.synth_payload_from_ns4p(data), index)["unison"]


def test_solo_keeps_one_layer_and_sets_or_keeps_its_unison():
    data = lp.with_levels(program(), {"synth_a": 90, "synth_b": 70, "piano_a": 50})
    two = su.solo(data, 1, 2)
    assert unison_of(two, 1) == 2
    assert lp.level_of(two, "synth_b") == 70
    assert lp.level_of(two, "synth_a") == 0 and lp.level_of(two, "piano_a") == 0
    assert unison_of(su.solo(two, 1, None), 1) == 2
    assert unison_of(su.solo(two, 1, 0), 1) == 0


def test_a_row_gives_what_unison_adds_and_the_side_to_mid_ratio():
    off = np.full((100, 2), 0.1)
    stored = np.stack([np.full(100, 0.3), np.full(100, 0.1)], axis=1)
    row = su.row_of("p", 1, "lle", stored, off)
    assert row["layer"] == "synth_b"
    assert abs(float(row["unison_adds_db"]) - 10 * np.log10(0.05 / 0.01)) < 0.06
    assert abs(float(row["side_mid_db"]) - 20 * np.log10(0.1 / 0.2)) < 0.06
