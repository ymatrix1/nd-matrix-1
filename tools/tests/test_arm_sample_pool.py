"""`arm_sample_pool`: the pure parts (the firmware run itself needs the local images)."""

from __future__ import annotations

import arm_sample_pool as sp
import arm_voice_mode as vm
import pytest


def test_record_of_takes_only_state_words() -> None:
    assert sp.record_of(0x92414) == 0
    assert sp.record_of(0x92414 + 0x38 * 55) == 55
    assert sp.record_of(0x92414 + 1) is None
    assert sp.record_of(0x92414 - 0x38) is None
    assert sp.record_of(0x92414 + 0x38 * sp.RECORDS) is None


def test_state_writes_keep_only_the_sample_dsp() -> None:
    writes = [("SY", 0x92414, 7), ("PNO", 0x92414, 8), ("SY", 0x92415, 9), ("SY", 0x9244C, 10)]
    assert sp.state_writes(writes) == [(0, 7), (1, 10)]


def test_key_words_name_the_dsp_and_drop_repeats() -> None:
    message = ("PNO", 2, 0xC1DCC, 0x0B000000)
    word = vm.decode_key_word(message[2], message[3])
    assert word is not None
    assert sp.key_words([message, message]) == [f"PNO2.{word.text()}"]
    assert sp.key_words([("SY", 0, 0x92414, 0x1C0794)]) == []


def test_format_events_joins_records_and_key_words() -> None:
    result = [(("on", 24, 90), [(0, 0x1C0794), (0, 0x1C07CD)], ["PNO2.v0"]), (("off", 24), [], [])]
    assert sp.format_events(result) == "on24 v0:1c0794 v0:1c07cd PNO2.v0\noff24"


def test_sequences_fill_the_pool_before_they_overflow_it() -> None:
    held = sp.SEQUENCES["order"]["held"]
    assert len(held) == 70 and len({event[1] for event in held}) == 70
    released = sp.SEQUENCES["release"]["released-30"]
    assert released.index(("off", 30)) == 48


def test_help_runs(capsys: pytest.CaptureFixture[str]) -> None:
    with pytest.raises(SystemExit) as done:
        sp.main(["--help"])
    assert done.value.code == 0
    assert "--unison" in capsys.readouterr().out
