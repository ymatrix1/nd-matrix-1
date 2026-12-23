"""Tests for the LLE against native filter comparison (synthetic signals, no firmware)."""

from __future__ import annotations

import struct

import numpy as np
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
