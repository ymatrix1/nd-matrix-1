"""Unit tests for tools/synth_layer_pan_probe.py."""

import pytest
import synth_layer_pan_probe as probe


def field(data: bytes, layer: int) -> int:
    bits = "".join(f"{b:08b}" for b in data)
    start = probe.PAN_BIT + probe.PAN_STRIDE * layer
    return int(bits[start : start + probe.PAN_BITS], 2)


def test_write_pan_sets_only_the_field_of_one_layer():
    base = bytes([0xFF]) * 500
    out = probe.write_pan(base, 0b0010100, layer=1)
    assert field(out, 1) == 0b0010100
    assert (field(out, 0), field(out, 2)) == (127, 127)
    assert sum(a != b for a, b in zip(base, out, strict=True)) <= 2
    assert probe.write_pan(out, 127, layer=1) == base


def test_write_pan_rejects_a_value_outside_seven_bits():
    with pytest.raises(ValueError):
        probe.write_pan(bytes(500), 128)


def test_effects_on_names_every_switched_on_effect():
    dry = {"synth": {"fx_a": {"reverb_enabled": False, "reverb_amount": 0.5}}}
    assert probe.effects_on(dry) == []
    wet = {
        "synth": {"fx_a": {"reverb_enabled": True, "delay_enabled": True}},
        "global": {"master_compressor": 0.3},
    }
    assert probe.effects_on(wet) == ["reverb_enabled", "delay_enabled", "master_compressor"]
