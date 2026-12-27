import lle_full_census as census
import lle_to_rotary as rotary

ROW = {
    "engines": ["piano"],
    "oracle_limits": ["piano_to_rotary"],
    "piano": "p.npno",
    "piano_layer": "A",
    "reverb_type": 0,
}


def test_the_loop_is_on_by_default(monkeypatch):
    monkeypatch.delenv(rotary.ENV, raising=False)
    assert rotary.enabled() and rotary.OPTION in census.oracle_config(ROW, "wet")


def test_opted_out_the_census_is_configured_as_without_the_loop(monkeypatch):
    monkeypatch.setenv(rotary.ENV, "0")
    assert set(census.oracle_chips(ROW)) == {"SMP", "PNO", "ORG", "FX"}
    assert not census.tapped(ROW), "without the loop it plays through the post stage"
    assert rotary.OPTION not in census.oracle_config(ROW, "wet")
    assert not rotary.enabled()


def test_the_loop_loads_pno_and_asks_the_runner_for_it(monkeypatch):
    monkeypatch.setenv(rotary.ENV, "1")
    chips = census.oracle_chips(ROW)
    assert chips == {"SMP": (1,), "FX": (1, 2), "PNO": (1, 2), "ORG": ()}
    for variant in ("wet", "dry"):
        args = census.oracle_config(ROW, variant)
        assert rotary.OPTION in args and "--fx-reverb" in args and "--smp-bus-tap" in args


def test_only_a_piano_only_to_rotary_program_takes_the_loop(monkeypatch):
    monkeypatch.setenv(rotary.ENV, "1")
    assert not rotary.wanted({**ROW, "oracle_limits": []})
    assert not rotary.wanted({**ROW, "engines": ["piano", "synth"]})
    assert rotary.chips({"engines": ["organ"]}) == {}


def test_the_work_directory_stamp_names_the_loop(monkeypatch, tmp_path):
    exe = tmp_path / "lle_engine_run"
    exe.write_bytes(b"x")
    monkeypatch.setenv(rotary.ENV, "0")
    plain = census.oracle_stamp(tmp_path, exe)
    monkeypatch.setenv(rotary.ENV, "1")
    assert f"{rotary.ENV}=1" in census.oracle_stamp(tmp_path, exe)
    assert rotary.ENV not in plain
