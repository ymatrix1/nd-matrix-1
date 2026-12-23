from __future__ import annotations

import ns4_rust_tables
import pytest


@pytest.mark.parametrize(
    ("path", "name", "first", "last"),
    [
        ("cbin/presets.rs", "FILTER_CUTOFF_HZ_TABLE", 14.0, 32000.0),
        ("cbin/presets.rs", "LFO_RATE_HZ_TABLE", 0.03, 523.0),
        ("synth/arp_rate.rs", "ARP_RATE_TABLE", 32.0, 2400.0),
    ],
)
def test_tables_are_read_whole(path, name, first, last):
    values = ns4_rust_tables.table(path, name)
    assert (len(values), values[0], values[-1]) == (128, first, last)


def test_a_missing_table_is_an_error():
    with pytest.raises(ValueError, match="NOPE"):
        ns4_rust_tables.table("cbin/presets.rs", "NOPE")
