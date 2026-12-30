"""Tests for the pure parts of `lle_piano_resonance_compare` (no firmware)."""

from __future__ import annotations

import json

import lle_piano_resonance_compare as rc
import numpy as np
import pytest


def scenario(name: str) -> rc.Scenario:
    return next(s for s in rc.SCENARIOS if s.name == name)


def test_each_part_plays_only_its_own_keys() -> None:
    sc = scenario("release-struck")
    assert sc.events("both") == ["1500:on:48:90", "9000:on:72:90", "13500:off:72"]
    assert sc.events("held") == ["1500:on:48:90"]
    assert sc.events("struck") == ["9000:on:72:90", "13500:off:72"]
    assert sc.parts == rc.PARTS


def test_a_pedal_scenario_has_a_pedal_only_part() -> None:
    sc = scenario("lift")
    assert sc.parts == (*rc.PARTS, rc.BASE)
    assert sc.events(rc.BASE) == ["4000:cc:64:127", "13500:cc:64:0"]
    assert sc.events("both")[-1] == "13500:cc:64:0"


def test_held_keys_are_rolled_unless_struck_together() -> None:
    assert scenario("chord-together").events("held") == [f"1500:on:{k}:90" for k in (48, 52, 55)]
    assert scenario("chord-rolled").events("held")[2] == "6300:on:55:90"


def test_every_window_fits_in_the_run() -> None:
    for sc in rc.SCENARIOS:
        assert all(at + rc.WINDOW < sc.ticks for _, at in sc.windows), sc.name


def test_the_native_switch_is_the_firmware_voices_flag() -> None:
    assert rc.native_flags("on") == ["--firmware-piano-resonance-voices"]
    assert rc.native_flags("off") == []
    assert rc.stem("lift", "held", "lle") == ".lift.held.lle"


def tone(hz: float, n: int) -> np.ndarray:
    return np.sin(2 * np.pi * hz * np.arange(n) / 43_402.343_75)


def test_the_signal_is_what_the_parts_do_not_explain() -> None:
    n = rc.frame(20_000)
    held, extra = tone(130.0, n), 0.1 * tone(523.0, n)
    struck = np.where(np.arange(n) >= rc.frame(9000), tone(440.0, n), 0.0)
    pedal = 0.2 * tone(60.0, n)
    # The struck note sits 3 samples late inside the mix; the pedal noise is in every render.
    both = held + np.roll(struck, 3) + extra + pedal
    got = rc.signal(both, held + pedal, struck + pedal, 9000, pedal)
    lo, hi = rc.frame(9000), rc.frame(9000 + rc.WINDOW)
    assert rc.under(got[lo:hi] - extra[lo:hi], rc.rms(extra[lo:hi])) < -100
    assert rc.under(got[lo:hi], rc.rms(struck[lo:hi])) == pytest.approx(-20.0, abs=0.1)


def test_levels_and_spectra() -> None:
    x = tone(440.0, 4096)
    assert rc.under(x * 0.5, rc.rms(x)) == pytest.approx(-6.02, abs=0.01)
    assert rc.under(x * 0, 1.0) == -200
    assert rc.spectrum_cosine(x, 3 * x) == pytest.approx(1.0)
    assert rc.spectrum_cosine(x, tone(2000.0, 4096)) < 0.01
    assert rc.spectrum_cosine(x, x * 0) == 0.0


def test_a_scenario_measures_every_window_of_both_native_sides() -> None:
    sc = scenario("release-held")
    n = rc.frame(sc.ticks)
    struck, held = tone(440.0, n), tone(130.0, n)
    renders = {}
    for side, level in (("lle", 0.1), ("on", 0.1), ("off", 0.0)):
        renders[side, "struck"], renders[side, "held"] = struck, held
        renders[side, "both"] = held + struck + level * tone(523.0, n)
    rows = rc.measure_scenario(renders, sc)
    assert [r["window"] for r in rows] == ["strike", "released"]
    assert rows[0]["lle"] == pytest.approx(-20.0, abs=0.2)
    assert rows[0]["spec"] == 1.0
    assert rows[0]["off"] < -100


def test_rows_are_picked_from_an_index_in_the_order_asked(tmp_path) -> None:
    index = tmp_path / "index.jsonl"
    rows = [{"entry": f"Program/Bank A/{n}.ns4p"} for n in ("Astoria Grand", "White Grand")]
    index.write_text("".join(json.dumps(r) + "\n" for r in rows))
    got = rc.pick_rows(index, ["White Grand", "Astoria Grand"])
    assert [r["entry"] for r in got] == [rows[1]["entry"], rows[0]["entry"]]
    with pytest.raises(SystemExit, match="Felt"):
        rc.pick_rows(index, ["Felt"])


def test_the_program_listing_reads_only_program_entries(tmp_path) -> None:
    import subprocess
    import sys
    import zipfile

    backup = tmp_path / "bank.ns4b"
    with zipfile.ZipFile(backup, "w") as z:
        z.writestr("Program/Bank A/One.ns4p", b"")
        z.writestr("Piano/Grand/Two.npno", b"")
    out = subprocess.run(
        [sys.executable, "-I", "-c", rc.LIST_PROGRAMS, str(backup)],
        check=True,
        capture_output=True,
        text=True,
    )
    assert out.stdout.splitlines() == ["Program/Bank A/One.ns4p"]
