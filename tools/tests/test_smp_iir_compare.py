"""Tests for the LLE against native filter comparison (synthetic signals, no firmware)."""

from __future__ import annotations

import struct

import arm_piano_timbre
import numpy as np
import pytest
import smp_iir_compare as m


def row_words(first: tuple[float, float, float, float, float]) -> list[int]:
    """A 55 word ROM row: `first` then ten unity sections."""
    values = list(first) + [1.0, 0.0, 0.0, 0.0, 0.0] * 10
    return [struct.unpack("<I", struct.pack("<f", v))[0] for v in values]


def test_rom_response_matches_the_measured_response_of_the_same_filter() -> None:
    rate = 48_000.0
    x = np.zeros((4096, 2))
    x[0] = 1.0
    y = x.copy()
    for n in range(1, len(y)):
        y[n] += 0.5 * y[n - 1]  # one pole, a1 = 0.5
    freqs = np.array([100.0, 1000.0, 8000.0])
    got = m.response_db(x, y, rate, freqs)
    want = m.rom_response_db(row_words((1.0, 0.0, 0.5, 0.0, 0.0)), freqs, rate)
    assert np.allclose(got, want, atol=1e-6)


def test_a_wrapping_load_doubles_the_first_sections_and_loses_the_rest() -> None:
    # synthetic table: every row has a gain of 2 in ROM section 0 and 1/4 in ROM section 5
    values = [1.0, 0.0, 0.0, 0.0, 0.0] * 11
    values[0], values[5 * 5] = 2.0, 0.25
    row = b"".join(struct.pack("<f", v) for v in values)
    at = arm_piano_timbre.FILTER_ROM - arm_piano_timbre.ARM_BASE
    code = bytes(at) + row * (max(m.FILTER_MODES) + 1)
    first = m.load_length_rows(code)[0]
    assert first["used"] == 2
    assert first["full_max"] == pytest.approx(20 * np.log10(0.5))
    assert first["wrap_min"] == pytest.approx(40 * np.log10(2.0))


def test_frequencies_without_input_energy_are_dropped() -> None:
    n = np.arange(48_000)
    x = np.sin(2 * np.pi * 1000 * n / 48_000)[:, None] * np.ones((1, 2))
    got = m.response_db(x, x, 48_000.0, np.array([1000.0, 5000.0]))
    assert got[0] == 0.0 and np.isnan(got[1])
    assert m.stats(np.array([np.nan, -2.0, 1.0])) == (1.5, 2.0)


def test_the_csv_has_a_header_and_four_decimals(tmp_path) -> None:  # noqa: ANN001
    out = tmp_path / "c.csv"
    m.write_csv([{"keq": 1, "x_db": 0.5}], out)
    assert out.read_text().splitlines()[1:] == ["keq,x_db", "1,0.5000"]


def test_rel_error_is_zero_for_the_filtered_signal_and_one_for_silence_in() -> None:
    row = row_words((1.0, 0.0, 0.5, 0.0, 0.0))
    x = np.random.default_rng(1).standard_normal((256, 2))
    y = np.stack([m.cascade(x[:, c], row) for c in range(2)], axis=1)
    assert m.rel_error(x, y, row) == 0.0
    assert m.rel_error(np.zeros_like(x), y, row) == 1.0


@pytest.mark.parametrize("post", [np.zeros((8, 2)), np.zeros((0, 2)), np.full((8, 2), np.nan)])
def test_rel_error_rejects_an_output_that_cannot_be_a_reference(post: np.ndarray) -> None:
    with pytest.raises(ValueError, match="silent"):
        m.rel_error(np.ones_like(post), post, row_words((1.0, 0.0, 0.0, 0.0, 0.0)))
