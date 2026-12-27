import census_tap_causes as tc


def row(**kw):
    base = {
        "entry": "Program/Bank A/X Y.ns4p",
        "engines": "synth",
        "tap": "pno2",
        "tap_db": -10.0,
        "native_peak_db": -12.0,
        "native_held_peak_db": -20.0,
        "native_held_rms_db": -26.0,
        "gap_db": 10.0,
        "resid_db": 0.0,
        "arp": False,
        "flags": [],
    }
    return base | kw


def test_each_cause_follows_its_rule():
    assert tc.causes_of(row(), {}) == [1]
    assert tc.causes_of(row(tap_db=15.0, arp=True), {}) == [1, 6, 9]
    assert tc.causes_of(row(engines="sample", tap="sy", tap_db=-200.0), {}) == [10]
    two = {"layers": {"piano_a": {}, "piano_b": {}}}
    assert tc.causes_of(row(engines="piano+synth", native_peak_db=-40.0), two) == [1, 4, 5, 7]
    assert tc.causes_of(row(engines="organ", tap="pno1", resid_db=-8.0), {}) == [8]
    assert tc.causes_of(row(engines="piano", tap="smp"), {}) == [3]


def test_a_tap_is_host_scale_only_with_a_small_spread_and_a_correlation():
    follows = tc.summarize("a", [(-10.0, -16.0), (-20.0, -26.5), (-30.0, -36.0)])
    assert follows["host_scale"] and follows["median_gap_db"] == 6.0
    flat = tc.summarize("b", [(-10.0, -16.0), (-10.0, -26.0), (-10.0, -36.0)])
    assert flat["corr"] is None and not flat["host_scale"]
    assert "| b | 3 |" in tc.table([flat])


def test_arp_programs_take_the_longer_render():
    short = [row(entry="a", arp=True, tap_db=-10.0, gap_db=None), row(entry="b")]
    longer = [row(entry="a", arp=True, native_held_peak_db=-16.0), row(entry="b", tap_db=0.0)]

    got = {r["entry"]: r for r in tc.merge_arp(short, longer)}

    assert got["a"]["gap_db"] == 6.0
    assert got["b"]["tap_db"] == -10.0


def test_the_full_census_gap_is_read_against_the_median_of_its_setup(tmp_path):
    path = tmp_path / "c.csv"
    path.write_text(
        "slug,status,config,dry_level\nBank_A__X_Y,ok,fw,4.0\nb,ok,fw,10.0\nc,ok,fw,12.0\n"
        "d,ok,piano,1.0\ne,silent,fw,9.0\n"
    )

    gaps = tc.full_gaps(path)

    assert gaps == {"Bank_A__X_Y": -6.0, "b": 0.0, "c": 2.0, "d": 0.0}
    assert tc.quiet_verdict(gaps["Bank_A__X_Y"]) == "native quieter than the firmware"
    assert tc.quiet_verdict(2.0) == "quiet on the firmware too"
    assert tc.quiet_verdict(None) == "no oracle level"
    line = tc.program_rows([row(native_peak_db=-40.0)], {}, gaps)[0]
    assert line["causes"] == "1 7" and line["quiet"] == "native quieter than the firmware"
    assert tc.cell(line["full_census_dry_gap_db"]) == "-6.0"


def test_an_earlier_census_fills_the_programs_that_were_not_run():
    old = [
        {"entry": "a", "engines": "synth", "tap": "pno2", "tap_db": "-10.0"},
        {"entry": "b", "engines": "sample", "tap": "sy", "tap_db": "-13.3"},
        {"entry": "c", "engines": "piano", "tap": "smp", "tap_db": "-20.0"},
        {"entry": "d", "engines": "organ", "tap": "", "tap_db": ""},
    ]
    ran = [{"entry": "a", "census": {"chips": {"PNO2": {"peak": 0.5}}}}]

    got, moved = tc.chain_records(ran, old)

    assert [r["entry"] for r in got] == ["a", "b", "c", "d"] and moved == 1
    assert abs(tc.tg.taps_of(got[1])["sy"] - -13.3) < 1e-9
    assert tc.tg.taps_of(got[2])["smp"] == -20.0
    assert tc.tg.taps_of(got[3]) == {}
    same = [{"entry": "a", "census": {"chips": {"PNO2": {"peak": 10 ** (-16.0206 / 20)}}}}]
    assert tc.chain_records(same, old)[1] == 0
    assert tc.chain_records([{"entry": "a", "census": {"chips": {}}}], old)[1] == 1


def test_the_census_slug_joins_hyphens_and_trailing_spaces():
    assert tc.census_slug("Program/Bank D/Vox Inna-Gadda.ns4p") == "Bank_D__Vox_Inna_Gadda"
    assert tc.census_slug("Program/Bank D/Dyno Stone Mk I .ns4p") == "Bank_D__Dyno_Stone_Mk_I"
    assert tc.census_slug("Program/Bank E/B3 & Pno.ns4p") == "Bank_E__B3_Pno"
    entry = "Program/Bank D/Vox Inna-Gadda.ns4p"
    line = tc.program_rows(
        [row(entry=entry, native_peak_db=-40.0)], {}, {"Bank_D__Vox_Inna_Gadda": -4.1}
    )[0]
    assert line["quiet"] == "native quieter than the firmware"
