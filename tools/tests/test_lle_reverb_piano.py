import lle_reverb_piano as rp


def row(fx: str, engines: list[str], kind: int | None = 4) -> dict:
    return {"fx": fx, "engines": engines, "reverb_type": kind, "slug": "x"}


def test_only_piano_programs_with_a_reverb_are_taken():
    assert rp.has_reverb(row("pno1:amp,rvb", ["piano"]))
    assert not rp.has_reverb(row("pno1:amp", ["piano"]))
    assert not rp.has_reverb(row("pno1:rvb syn1:rvb", ["piano", "synth"]))
    assert not rp.has_reverb(row("pno1:rvb", ["piano"], None))


def test_the_limit_per_type_keeps_the_first_programs_of_each():
    rows = [row("pno1:rvb", ["piano"], k) for k in (4, 4, 6)]
    assert rp.per_type(rows, 1) == [rows[0], rows[2]]
    assert rp.per_type(rows, 0) == rows


def test_the_to_rotary_limit_is_dropped_and_the_others_stay():
    limited = {"oracle_limits": ["piano_to_rotary", "delay_full_wet"]}
    assert rp.on_firmware_routing(limited)["oracle_limits"] == ["delay_full_wet"]
    assert limited["oracle_limits"][0] == "piano_to_rotary"


def test_the_states_name_the_switch_both_ways():
    assert rp.STATES == {
        "engine": "no_reverb_piano_routine",
        "firmware": "reverb_piano_routine",
    }


def test_only_the_reverb_variants_of_a_split_are_rendered():
    rows = [{"slug": "a.amp"}, {"slug": "a.rvb"}]
    assert rp.reverb_rows(rows) == [rows[1]]
