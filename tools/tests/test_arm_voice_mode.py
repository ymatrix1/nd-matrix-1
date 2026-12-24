"""Unit tests for tools/arm_voice_mode.py (pure helpers; the Unicorn runs need local firmware)."""

from __future__ import annotations

import arm_voice_mode as vm
import pytest


def test_key_word_decodes_status_note_velocity_and_code():
    word = vm.decode_key_word(0xC1DCD, 0x0B04BA40)
    assert word == vm.KeyWord(voice=1, status=0x0B, note=64, velocity=0xBA, code=0x40)
    assert word.text() == "v1:0b/64/ba/40"


def test_key_bytes_below_c4_are_signed_and_other_addresses_are_ignored():
    assert vm.decode_key_word(0xC1DCC, 0x08F4E200).note == 48
    assert vm.decode_key_word(0xC1DCC, 0x08F4E200).text() == "v0:08/48/e2"
    assert vm.decode_key_word(0xE0024, 1) is None


def test_patch_sets_only_the_named_bits():
    blank = bytes(868)
    patched = vm.patch_program(blank, legato=1, mono=0, prio=2, glide=90)
    bits = "".join(f"{b:08b}" for b in patched)
    assert bits[3325:3327] == "10"
    assert bits[3327:3329] == "10"
    assert int(bits[3329:3336], 2) == 90
    assert bits.count("1") == 1 + 1 + bin(90).count("1")


def test_patch_clears_bits_and_rejects_an_oversized_value():
    full = bytes([0xFF]) * 868
    assert vm.patch_program(full, mono=0)[3326 // 8] == 0xFF & ~(0x80 >> (3326 % 8))
    with pytest.raises(ValueError, match="does not fit"):
        vm.patch_program(full, prio=4)


def test_patch_command_writes_the_patched_file(tmp_path):
    source = tmp_path / "p.ns4p"
    source.write_bytes(bytes(868))
    out = tmp_path / "out" / "q.ns4p"
    assert vm.main(["patch", str(source), str(out), "--legato", "1"]) == 0
    assert out.read_bytes() == vm.patch_program(bytes(868), legato=1)


def test_format_result_lists_events_and_words():
    word = vm.decode_key_word(0xC1DCD, 0x0B00E240)
    line = vm.format_result([(("on", 60, 100), [word]), (("off", 60), [])])
    assert line == "on60@100[v1:0b/60/e2/40]  off60[]"


def test_sequences_press_out_of_pitch_order():
    pressed = [e[1] for e in vm.SEQUENCES["stack"] if e[0] == "on"]
    assert pressed != sorted(pressed) and pressed != sorted(pressed, reverse=True)


def test_midi_builds_key_and_pedal_messages():
    assert vm.midi(("on", 60, 100)) == bytes([0x90, 60, 100])
    assert vm.midi(("off", 60)) == bytes([0x80, 60, 0])
    assert vm.midi(("sus", 127)) == bytes([0xB0, 64, 127])
    assert vm.midi(("sos", 0)) == bytes([0xB0, 66, 0])


def test_the_pedal_sequences_lift_the_pedal_they_press():
    full = vm.PEDAL_SEQUENCES["full"]
    assert full[2:5] == [("sus", 127), ("off", 60), ("sus", 0)]
    assert vm.PEDAL_SEQUENCES["full-half"][4:6] == [("sus", 64), ("sus", 0)]
    for name, sequence in vm.PEDAL_SEQUENCES.items():
        pedals = [e for e in sequence if e[0] in vm.PEDAL_CC]
        assert pedals[0][1] > 0 and pedals[-1][1] == 0, name


def test_arp_gate_sets_run_and_gate_mode_and_clears_the_clock_bit():
    import arm_arp_flag_trace as ft

    def field(program: bytes, name: str) -> int:
        start, width = ft.LAYER_FIELDS[name]
        base = ft.sf.NS4P_SYNTH_OFFSET * 8 + ft.bs.LAYER_BASES[0]
        value = int.from_bytes(program, "big") >> (len(program) * 8 - base - start - width)
        return value & ((1 << width) - 1)

    before = bytes([0xFF]) * 868
    patched = vm.arp_gate(before)
    assert [field(patched, n) for n in ("run", "mode", "mst_clk")] == [1, 2, 0]
    changed = sum(bin(a ^ b).count("1") for a, b in zip(before, patched, strict=True))
    wanted = {"run": 1, "mode": 2, "mst_clk": 0}
    assert changed == sum(bin(field(before, n) ^ v).count("1") for n, v in wanted.items())
