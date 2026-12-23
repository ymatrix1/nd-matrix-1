"""`ns4_inspect` must read the bits the Rust decoder reads (`crates/nord-core/src/cbin`)."""

from __future__ import annotations

import lle_level_patch
import ns4_inspect
import pytest

PIANO_LAYER = 104
SYNTH_LAYER, SYNTH_SOUND = 248, 1472


def bits(size: int, *fields: tuple[int, int, int]) -> bytes:
    buf = bytearray(size)
    for pos, width, value in fields:
        for i in range(width):
            if (value >> (width - 1 - i)) & 1:
                buf[(pos + i) // 8] |= 1 << (7 - (pos + i) % 8)
    return bytes(buf)


def synth_layer(*fields: tuple[int, int, int]) -> dict:
    reader = ns4_inspect.BitReader(bits(493, *fields))
    return ns4_inspect._decode_synth_layer(reader, SYNTH_LAYER, SYNTH_SOUND, True, 1.0, 0.0)


@pytest.mark.parametrize(
    ("setting", "note"), list(enumerate([36, 41, 48, 53, 60, 65, 72, 77, 84, 89, 96]))
)
def test_split_positions_start_at_c2(setting, note):
    glb = ns4_inspect.decode_global_payload(bits(45, (12, 4, setting)))
    assert glb["split_points"][0] == note


def test_piano_layer_fields_sit_where_the_rust_decoder_reads_them():
    at = PIANO_LAYER
    payload = bits(
        147,
        (at + 18, 3, 3),
        (at + 21, 5, 17),
        (at + 26, 2, 2),
        (at + 28, 32, 0x444EBB81),
        (at + 60, 2, 2),
        (at + 62, 1, 1),
        (at + 63, 2, 2),
        (at + 65, 2, 1),
        (at + 67, 2, 3),
        (at + 70, 3, 6),
    )
    layer = ns4_inspect.decode_piano_payload(payload)["layer_a"]
    assert (layer["category"], layer["model_id"], layer["variation"]) == ("Clav", 17, 2)
    assert layer["name_hash"] == "0x444ebb81"
    assert (layer["acoustic_level"], layer["pedal_noise"]) == (2, True)
    assert (layer["touch"], layer["unison"], layer["dyn_comp"]) == ("Light", 1, 3)
    assert layer["timbre"] == "Bright"


@pytest.mark.parametrize(("raw", "touch"), [(0, "Heavy"), (1, "Medium"), (2, "Light")])
def test_piano_touch_values_follow_the_firmware_order(raw, touch):
    payload = bits(147, (PIANO_LAYER + 63, 2, raw))
    assert ns4_inspect.decode_piano_payload(payload)["layer_a"]["touch"] == touch


def test_synth_oscillator_fields_sit_where_the_rust_decoder_reads_them():
    layer = synth_layer(
        (SYNTH_LAYER + 26, 32, 0x83923254),
        (SYNTH_SOUND + 10, 2, 3),
        (SYNTH_SOUND + 15, 3, 5),
        (SYNTH_SOUND + 19, 6, 42),
    )
    assert layer["sample_id"] == "0x83923254"
    assert (layer["osc_type"], layer["osc_category"], layer["osc_wave"]) == (3, 5, 42)


def test_synth_displayed_values_use_the_rust_tables():
    layer = synth_layer(
        (SYNTH_SOUND + 221, 7, 127),
        (SYNTH_SOUND + 133, 7, 127),
        (SYNTH_LAYER + 175, 7, 127),
    )
    assert layer["filter_cutoff_hz"] == 32000.0
    assert layer["lfo_rate"] == 523.0
    assert layer["arp_bpm"] == 1200.0


def test_the_sample_id_patch_writes_the_bits_the_decoder_reads():
    assert lle_level_patch.SAMPLE_ID_BIT == SYNTH_LAYER + 26
