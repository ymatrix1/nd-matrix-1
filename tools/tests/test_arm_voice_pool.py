"""Tests for the voice pool probe (no firmware needed)."""

import arm_voice_mode as vm
import arm_voice_pool as vp


def test_the_sequences_fill_the_pool_before_they_test_a_rule():
    for name, sequence in vp.SEQUENCES.items():
        if name != "restrike":
            assert sum(e[0] == "on" for e in sequence[:48]) == 48, name


def test_descending_starts_at_the_highest_key():
    notes = [e[1] for e in vp.SEQUENCES["descending"][:48]]
    assert notes[0] == max(notes) and notes[-1] == min(notes)


def test_events_name_the_dsp_of_each_voice():
    word = vm.KeyWord(voice=3, status=0x2B, note=36, velocity=0x5A, code=0)
    text = vp.format_events([(("on", 36, 90), [("ORG1", word)])])
    assert text == "on36[ORG1.v3:2b/36/5a]"
