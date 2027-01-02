import lle_level_patch as lp
import ns4_synth_fields as sf
import numpy as np
import synth_filter_lle_check as fc


def program() -> bytes:
    return bytes(sf.NS4P_SYNTH_OFFSET + 1000)


def layer_a(data: bytes, name: str) -> int:
    offset, width = fc.EXTRA[name]
    bit = sf.NS4P_SYNTH_OFFSET * 8 + sf.SOUND_BASES[0] + offset
    return lp.get_bits(data, bit, width)


def test_patched_writes_the_case_and_keeps_synth_a_alone():
    case = fc.Case("drive", "HighPass", 100, resonance=64, env_amount=32, drive=3)
    data = fc.patched(lp.with_levels(program(), {"synth_b": 90}), case)
    assert [layer_a(data, n) for n in ("cutoff", "resonance", "env_amount", "drive")] == [
        100,
        64,
        32,
        3,
    ]
    fields = sf.read_layer_fields(sf.synth_payload_from_ns4p(data), 0)
    assert fields["filter_type"] == fc.TYPES["HighPass"]
    assert (fields["filter_on"], fields["osc_wave"], fields["unison"]) == (1, 3, 0)
    assert lp.level_of(data, "synth_a") == 100
    assert lp.level_of(data, "synth_b") == 0


def test_the_reference_case_has_the_filter_off():
    data = fc.patched(program(), fc.REFERENCE)
    assert sf.read_layer_fields(sf.synth_payload_from_ns4p(data), 0)["filter_on"] == 0


def test_cases_cover_the_four_gaps_with_unique_names():
    cases = fc.cases()
    assert {c.gap for c in cases} == set(fc.VARIANTS)
    assert len({c.slug for c in cases}) == len(cases)
    assert not any(c.gap == "env_amount" and c.filter == "Ladder24" for c in cases)


def test_harmonics_are_read_at_multiples_of_the_fundamental():
    rate = 48_000.0
    t = np.arange(int(0.4 * rate)) / rate
    x = 0.5 * np.sin(2 * np.pi * 130.8 * t) + 0.05 * np.sin(2 * np.pi * 3 * 130.8 * t)
    spec = fc.spectrum(np.stack([x, x], axis=1), rate)
    f0 = fc.fundamental(spec, rate)
    assert abs(f0 - 130.8) < 1.0
    h = fc.harmonics(spec, rate, f0)
    assert abs((h[2] - h[0]) + 20.0) < 0.5
    assert h[1] - h[0] < -60.0


def test_response_takes_a_missing_reference_harmonic_against_the_fundamental():
    reference = np.array([-10.0, -120.0, -20.0])
    filtered = np.array([-13.0, -40.0, -30.0])
    assert fc.response(filtered, reference).tolist() == [-3.0, -30.0, -10.0]
    assert fc.response(np.array([-200.0]), reference[:1]).tolist() == [fc.FLOOR_DB]


def test_error_ignores_harmonics_both_sides_floor():
    a = np.array([0.0, fc.FLOOR_DB, -10.0])
    b = np.array([-3.0, fc.FLOOR_DB, -14.0])
    assert abs(fc.error_db(a, b) - np.sqrt((9 + 16) / 2)) < 1e-9
    floor = np.array([fc.FLOOR_DB])
    assert fc.error_db(floor, floor) == 0.0


def test_summary_reports_median_and_worst_per_gap_and_variant():
    rows = fc.rows_of(fc.Case("lp_hp", "LPHP", 59), {"default": 1.0, "legacy": 9.0})
    rows += fc.rows_of(fc.Case("lp_hp", "LPHP", 75), {"default": 3.0, "legacy": 7.0})
    assert "lp_hp default 2.0 3.0 2" in fc.summary(rows)
    assert "lp_hp legacy 8.0 9.0 2" in fc.summary(rows)


def test_programs_with_gaps_keeps_synth_layers_with_the_filter_on(monkeypatch):
    units = {
        "b": [("synth", {"s": {"filter_on": True}})],
        "a": [("fx", {}), ("synth", {"s": {"filter_on": True}})],
        "c": [("synth", {"s": {"filter_on": False}})],
        "d": [("organ", {})],
    }
    monkeypatch.setattr(fc.pg, "units", lambda r: units[r["entry"]])
    assert fc.programs_with_gaps([{"entry": e} for e in "bacd"]) == ["a", "b"]
