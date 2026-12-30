"""Pure parts of `arm_midi_cc_open` and the committed results of its ARM run."""

import csv
from pathlib import Path

import arm_midi_cc_open as amo

LAWS_CSV = Path(__file__).resolve().parents[2] / "docs/research/data/midi-cc-laws.csv"


def test_knob_law_spans_each_range_and_is_v_times_128_over_14_bits():
    assert [amo.knob(v, -60, 60) for v in (0, 64, 127)] == [-60, 0, 60]
    assert [amo.knob(v, 0, 1) for v in (63, 64)] == [0, 1]
    assert all(amo.knob(v, 0, 16383) == v * 128 for v in range(128))


def test_an_unchanged_value_is_not_stored_again():
    assert amo.held([None, 3, None, 5]) == [None, 3, 3, 5]
    switch = [0 if v == 0 else (1 if v == 64 else None) for v in range(128)]
    assert amo.values_off(switch, 0, 1) == 0
    assert amo.values_off([v + 1 for v in range(128)], 0, 127) == 128


def test_the_dispatcher_read_is_not_a_handler_read():
    assert amo.handler_reads([0, 0x10, 8, 0x10, 0]) == [8, 0x10]
    assert amo.handler_reads([0, 0]) == []


def test_parameter_table_holds_names_and_ranges():
    params = amo.param_table(amo.PARAMS_CSV)
    assert params[0xD1] == ("Edt_Com_kFxEnable", 0, 1)


def test_signed_words():
    assert amo.signed(0xFFFFFFC4) == -60
    assert amo.signed(60) == 60


def test_every_measured_controller_follows_the_law():
    with LAWS_CSV.open(encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    assert {int(r["cc"]) for r in rows} == set(amo.LAW_CCS)
    assert all(r["values_off"] == "0" for r in rows)
