"""Tests for the voice pool probe (no firmware needed)."""

from argparse import Namespace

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


def test_the_pedal_and_kb_hold_cases_are_picked_by_their_flags():
    def pick(**flags):
        base = {"pedals": False, "kb_hold": False, "as_is": False}
        return vp.sequences(Namespace(**{**base, **flags}))

    assert pick(pedals=True) is vp.PEDAL_SEQUENCES
    assert pick(kb_hold=True) is vp.KB_HOLD_SEQUENCES
    assert pick(as_is=True) is vp.LAYER_SEQUENCES
    assert pick() is vp.SEQUENCES


def test_every_pedal_event_has_a_midi_controller():
    for name, sequence in vp.PEDAL_SEQUENCES.items():
        assert any(e[0] in vm.PEDAL_CC for e in sequence), name
        for event in sequence:
            assert len(vm.midi(event)) == 3, name


def test_the_voice_count_and_the_rust_constant_are_read():
    word = vm.KeyWord(voice=3, status=0x2B, note=36, velocity=0x5A, code=0)
    result = [(("on", 36, 90), [("PNO2", word)]), (("on", 37, 90), [("ORG1", word)])]
    assert vp.voices_taken(result + result) == 2
    assert vp.rust_pool_size(vp.RUST_POOL.read_text(encoding="utf-8")) == 48
