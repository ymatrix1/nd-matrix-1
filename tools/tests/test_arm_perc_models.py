"""Tests of the pure parts of `arm_perc_models`, without the firmware."""

from __future__ import annotations

from pathlib import Path

import arm_perc_models as pm


def test_differing_words_reports_added_removed_and_changed_writes() -> None:
    off = [("on", 1, 0x10, 5), ("on", 1, 0x11, 6), ("off", 1, 0x10, 0)]
    assert pm.differing_words(off, list(off)) == []
    assert pm.differing_words(off, [*off, ("on", 1, 0x20, 1)]) == [0x20]
    assert pm.differing_words(off, off[:2]) == [0x10]
    assert pm.differing_words(off, [("on", 1, 0x10, 5), ("on", 1, 0x11, 7), off[2]]) == [0x11]


def test_the_models_follow_the_firmware_order_and_the_on_setting_uses_the_third() -> None:
    assert pm.MODELS == ("B3", "Vox", "Farfisa", "Pipe1", "Pipe2", "B3 Bass")
    assert pm.OFF[0] == 0
    assert pm.ON[:2] == (1, 1)


def test_arguments_default_to_every_model() -> None:
    a = pm.parse_args(["c.bin", "s.bin", "k.snap"])
    assert (a.code, a.cache, a.models) == (Path("c.bin"), Path("k.snap"), [0, 1, 2, 3, 4, 5])
    assert pm.parse_args(["c", "s", "k", "--models", "2"]).models == [2]
