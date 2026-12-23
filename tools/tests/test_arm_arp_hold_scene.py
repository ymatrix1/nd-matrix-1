"""Pure parts of `tools/arm_arp_hold_scene.py` (no firmware needed)."""

import arm_arp_hold_scene as hs
import pytest


def test_kb_hold_bit_is_the_one_the_recall_tool_reads():
    blank = bytes(868)
    on = hs.set_kb_hold(blank, True)
    changed = [i for i, (a, b) in enumerate(zip(blank, on, strict=True)) if a != b]
    assert changed == [hs.PAYLOAD_START + 327 + 207 // 8]
    assert hs.set_kb_hold(on, False) == blank


def test_a_layer_hold_switch_is_cleared_alone():
    stored = bytes([0xFF]) * 868
    # Stored bits 2998, 3406 and 3814 after the 48-byte header, one per synth layer.
    for layer, index in (("A", 422), ("B", 473), ("C", 524)):
        off = hs.clear_layer_hold(stored, layer)
        changed = [(i, a ^ b) for i, (a, b) in enumerate(zip(stored, off, strict=True)) if a != b]
        assert changed == [(index, 0x02)], layer


def test_script_items():
    assert hs.parse_script("+60,w300,scene,hold,-60") == [
        ("on", 60),
        ("wait", 300),
        ("panel", 0),
        ("panel", 1),
        ("off", 60),
    ]
    with pytest.raises(ValueError, match="unknown"):
        hs.parse_script("+60,sustain")


def test_gate_fraction_is_note_over_step():
    words = [(0, 1, 3, 60), (200, 1, 0, 60), (300, 1, 3, 64), (500, 1, 0, 64), (600, 1, 3, 67)]
    assert hs.gate_fractions(words) == [pytest.approx(2 / 3)] * 2
    assert hs.gate_fractions(words[:1]) == []


def test_gate_duty_counts_open_time_between_openings():
    o = hs.GATE_OPEN
    writes = [(0, o), (10, o), (200, 0), (300, o), (500, 0), (600, o)]
    assert hs.gate_duty(writes) == pytest.approx(2 / 3)
    assert hs.gate_duty(writes[:3]) is None


def test_status_byte_gives_the_layer_and_the_edge():
    words = [(0, 1, 0x03, 60), (0, 2, 0x43, 72), (0, 3, 0x0B, 67), (9, 1, 0x00, 60)]
    assert {k: len(v) for k, v in hs.by_layer(words).items()} == {"A": 3, "C": 1}
    assert [hs.is_on(w[2]) for w in words] == [True, True, True, False]
    assert hs.layer_of(0x23) == "B"


def test_report_has_the_notes_of_each_layer():
    line = hs.report([(0, 1, 3, 60), (0, 2, 0x23, 72), (200, 1, 0, 60)], [])
    assert "A: keyed on [60]" in line and "B: keyed on [72]" in line
    assert "key words 3" in line and "(0 float writes)" in line
    assert "no layer" in hs.report([], [])
    line = hs.report([(0, 1, 3, 60), (200, 1, 0, 60), (300, 1, 3, 64)], [], [4, 0, 2])
    assert "arp step 0..4" in line and "arp gate [0.67]" in line
