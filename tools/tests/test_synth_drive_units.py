import lle_level_patch as lp
import numpy as np
import synth_drive_units as du


def test_with_drive_sets_the_two_bits_and_mutes_the_other_layers():
    data = lp.with_levels(bytes(900), {"synth_a": 90, "synth_b": 70})
    out = du.with_drive(data, 3)
    assert lp.get_bits(out, du.DRIVE_BIT, 2) == 3
    assert lp.level_of(out, "synth_a") == 90
    assert lp.level_of(out, "synth_b") == 0


def test_stats_reads_the_harmonics_against_the_fundamental():
    t = np.arange(int(0.4 * 48_000)) / 48_000
    x = np.sin(2 * np.pi * du.F0 * t) + 0.1 * np.sin(2 * np.pi * 2 * du.F0 * t)
    _, h2, h3 = du.stats(np.stack([x, x], axis=1), 48_000.0)
    assert abs(h2 + 20.0) < 0.3
    assert h3 < -60.0


def test_table_takes_each_level_against_its_own_drive_0():
    steps = [{"lle": (-20.0, -5.0, -6.0)}, {"lle": (-18.0, -4.0, -6.0)}]
    rows = du.table("p", steps)
    assert [r["level_over_d0_db"] for r in rows] == ["0.0", "2.0"]
