"""Tests of the pure parts of `arm_poly_perc`, without the firmware."""

from __future__ import annotations

from pathlib import Path
from types import SimpleNamespace

import arm_edit_capture as aec
import arm_poly_perc as pp
import pytest


def test_block_summary_counts_only_the_words_of_the_edit() -> None:
    writes = [(0x95240, 5), (0x95241, 0), (0x953CF, 7), (0x953D0, 9)]
    assert pp.block_summary(writes) == (2, 1)


def test_differing_events_reports_changed_and_missing_events() -> None:
    base = [[(1, 2)], [(3, 4)]]
    assert pp.differing_events(base, [list(e) for e in base]) == []
    assert pp.differing_events(base, [[(1, 2)], [(3, 5)]]) == [1]
    assert pp.differing_events(base, [[(1, 2)]]) == [1]


def test_the_script_releases_every_key_it_presses() -> None:
    held: set[int] = set()
    for down, key in pp.SCRIPT:
        if down:
            held.add(key)
        else:
            held.remove(key)
    assert not held


def test_arguments_are_the_images_and_the_cache() -> None:
    a = pp.parse_args(["c.bin", "s.bin", "k.snap"])
    assert (a.code, a.sram, a.cache) == (Path("c.bin"), Path("s.bin"), Path("k.snap"))


@pytest.mark.parametrize("failing", ["enable", "harmonic"])
def test_a_failed_percussion_setup_edit_stops_the_run(failing: str) -> None:
    ids = {"enable": 1, "harmonic": 2}

    def apply_value(emu, store, edit_id, value, window):  # noqa: ANN001, ANN202
        return [], [], "fault" if edit_id == ids[failing] else ""

    fake = SimpleNamespace(apply_value=apply_value, checked_messages=aec.checked_messages)
    with pytest.raises(RuntimeError, match=f"percussion {failing} = .: fault"):
        pp.set_up_percussion(fake, None, 0, ids)
