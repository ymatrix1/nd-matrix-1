"""Tests of tools/pru_delay.py helpers (synthetic memory, no firmware)."""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import pru_delay as pd  # noqa: E402
from pru_emu import Pru  # noqa: E402


def test_record_and_position_live_in_data_ram():
    pru = Pru(b"", {})
    pd.set_record(pru, 3, 2000, 1000, 15, 6)
    assert pru.peek(pd.DRAM + 8 + 36, 12) == bytes.fromhex("d0070000e80300000f000600")
    pru.poke(pd.DRAM + 0x80 + 12, b"\x10\x27\x00\x00")
    assert pd.position(pru, 3) == 10_000


def test_weights_are_the_two_byte_stores_to_the_dsp():
    pru = Pru(b"", {})
    pru.stores = [(pd.DSP, b"\x0f\x00"), (pd.DSP + 4, bytes(8)), (pd.DRAM, b"\x01\x00")]
    assert pd.weights(pru) == [15]


def test_synth_records_carry_the_pair_flag():
    assert pd.flags_of(pd.SYNTH) & pd.PAIR_FLAG and not pd.flags_of(pd.PIANO) & pd.PAIR_FLAG


def test_time_constant_of_the_glide_pole():
    factor = (8190 / 8192) ** 4096
    assert math.isclose(pd.time_constant_s(factor, 4096, 43_402.344), 0.09436, rel_tol=1e-3)


def stores(offset: int, data: bytes) -> list[tuple[int, int]]:
    return [(offset + i, byte) for i, byte in enumerate(data)]


def test_field_events_group_the_bytes_of_a_record_in_write_order():
    base = 8 + 12 * 3
    writes = (
        stores(base + 4, (500).to_bytes(4, "little"))
        + stores(base + 8, bytes(2))
        + stores(base, (900).to_bytes(4, "little"))
        + stores(base + 8, (15).to_bytes(2, "little"))
    )
    events = pd.field_events(writes, 3)
    assert events == [("lenB", 500), ("step", 0), ("lenA", 900), ("step", 15)]
    assert pd.digital_ok(events, 500) and not pd.digital_ok(events, 501)
    assert pd.analog_ok([("lenA", 900)]) and not pd.analog_ok(events)
    assert pd.field_events(stores(base, bytes([1, 0, 0, 0])) * 2, 3) == [("lenA", 1)] * 2


def test_tap_bytes_halves_the_slots_of_a_synth_unit():
    assert pd.tap_bytes(pd.SYNTH, 2000) == 64_000
    assert pd.tap_bytes(pd.PIANO, 2000) == 128_000


def test_zero_window_counts_between_the_two_step_stores():
    marks = [(34, 4, 1), (100, 8, 0), (100, 9, 0), (900, 0, 7), (1600, 8, pd.STEP_FADE)]
    assert pd.zero_window(marks) == 1500


def test_an_early_change_lands_one_spacing_after_itself():
    assert pd.RATE_LIMIT_TICKS / 24_000 == 0.25
    assert [pd.landing_tick(t) for t in (4800, 5999, 6000, 9000)] == [10800, 11999, 6000, 9000]
    # the boundary cases `record` runs agree with it
    assert [int(pd.landing_tick(t) == t) for t, _ in pd.LIMIT_CASES[1:]] == [0, 1]
