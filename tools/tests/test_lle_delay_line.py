import wave

import lle_delay_line as dl


def row(slug: str, engine: str, line: str, both: str) -> dict:
    return {
        "slug": slug,
        "engine_residual": engine,
        "line_residual": line,
        "both_residual": both,
    }


def test_a_row_has_a_delay_when_one_block_lists_it():
    assert dl.has_delay({"fx": "pno1:rvb syn1:dly,rvb"})
    assert not dl.has_delay({"fx": "pno1:rvb"})
    assert not dl.has_delay({"fx": ""})


def test_each_port_state_is_judged_against_the_engine():
    rows = [row("a", "-10", "-20", "-10.2"), row("b", "-20", "-19", "-30")]
    assert dl.moved(rows, "line") == {"better": ["a"], "worse": ["b"]}
    assert dl.moved(rows, "both") == {"better": ["b"], "worse": []}


def test_the_stand_in_is_a_stereo_wav_that_is_not_silent(tmp_path):
    path = tmp_path / "x.wav"
    dl.stand_in(path, 8)
    with wave.open(str(path), "rb") as w:
        assert (w.getnchannels(), w.getnframes()) == (2, 8)
        assert any(w.readframes(8))


def test_the_to_rotary_limit_is_dropped_and_the_others_stay():
    limited = {"oracle_limits": ["piano_to_rotary", "delay_full_wet"]}
    assert dl.on_firmware_routing(limited)["oracle_limits"] == ["delay_full_wet"]
    assert limited["oracle_limits"][0] == "piano_to_rotary"


def test_the_states_name_both_switches_so_a_default_change_moves_none():
    for value in dl.STATES.values():
        names = value.split(",")
        assert {"delay_line", "no_delay_line"} & set(names)
        assert {"delay_analog_fw", "no_delay_analog_fw"} & set(names)
