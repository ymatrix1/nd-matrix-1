"""Pure functions of `tools/synth_voice_compare.py` (no firmware, no LLE run)."""

import struct
import zlib

import pytest
import synth_voice_compare as c


def program(body: bytes) -> bytes:
    """A CBIN-shaped blob with a valid CRC over everything from offset 44."""
    data = bytearray(c.CRC_FROM) + body
    struct.pack_into("<I", data, c.CRC_AT, zlib.crc32(body))
    return bytes(data)


def test_patch_keeps_the_crc_valid_and_carries_only_the_difference():
    original = program(bytes([0x5A, 0x0F, 0xF0]))
    plain = program(bytes([0x00, 0x0F, 0x00]))
    edited = program(bytes([0x00, 0x1F, 0x00]))
    out = c.patch_bytes(original, plain, edited)
    assert out[c.CRC_FROM :] == bytes([0x5A, 0x1F, 0xF0])
    assert struct.unpack_from("<I", out, c.CRC_AT)[0] == zlib.crc32(out[c.CRC_FROM :])


def doc() -> dict:
    fx = {k: True for k in ("delay_enabled", "reverb_enabled", "mod1_enabled", "mod2_enabled",
                            "amp_enabled", "comp_enabled")}  # fmt: skip
    synth = {f"layer_{n}": {"enabled": True, "knobs": {"amp": {}}} for n in "abc"}
    synth.update({f"fx_{n}": dict(fx) for n in "abc"})
    return {
        "global": {"master_compressor": 0.7},
        "organ": {"layer_a_enabled": True, "layer_a_level": 1.0},
        "piano": {"layer_a": {"enabled": True, "level": 0.5}},
        "synth": synth,
    }


def test_reduce_leaves_only_the_layer_under_test():
    before = doc()
    out = c.reduce_program(before, "b", {"unison": 0})
    assert [out["synth"][f"layer_{n}"]["enabled"] for n in "abc"] == [False, True, False]
    assert out["synth"]["layer_a"]["level"] == 0.0
    assert out["synth"]["layer_b"]["level"] == 1.0 and out["synth"]["layer_b"]["unison"] == 0
    assert out["synth"]["layer_b"]["filter_on"] is False
    assert not any(out["synth"]["fx_b"].values())
    assert out["organ"] == {"layer_a_enabled": False, "layer_a_level": 0.0}
    assert out["piano"]["layer_a"] == {"enabled": False, "level": 0.0}
    assert out["global"]["master_compressor"] == 0.0
    assert out["global"]["section_enable_i"] == out["global"]["section_enable_ii"] == 1
    assert before == doc(), "the input is not changed"


def record(channel: int, words: list[float]) -> bytes:
    return struct.pack("<I8f", channel, *words)


def test_records_of_one_pass_add_and_the_lanes_are_left_and_right():
    pass_one = record(0, [1, 2, 1, 2, 1, 2, 1, 2]) + record(2, [1, 0, 1, 0, 1, 0, 1, 0])
    pass_two = record(0, [3, 4, 3, 4, 3, 4, 3, 4])
    left, right = c.records_to_stereo(pass_one + pass_two + b"\x00")
    assert left == [2.0] * 4 + [3.0] * 4
    assert right == [2.0] * 4 + [4.0] * 4


def test_spectrum_helpers_see_the_tone_and_its_level():
    np = pytest.importorskip("numpy")
    rate = 48_000.0
    tone = 0.5 * np.sin(2 * np.pi * 1000.0 * np.arange(48_000) / rate)
    assert c.peak_hz(tone, rate) == pytest.approx(1000.0, abs=0.5)
    assert c.db(tone) == pytest.approx(-9.03, abs=0.02)
    bands = c.band_levels(tone, rate)
    assert bands.argmax() == 10 and bands.sum() == pytest.approx(0.125, rel=0.01)
    other = c.band_levels(tone + 0.5 * np.sin(2 * np.pi * 3000.0 * np.arange(48_000) / rate), rate)
    assert c.shape_error_db(bands, bands) == 0.0
    assert c.shape_error_db(other, bands) > 1.0


def test_width_is_zero_for_mono_and_two_for_opposite_channels():
    pytest.importorskip("numpy")
    assert c.width(([1.0, -1.0], [1.0, -1.0])) == 0.0
    assert c.width(([1.0, -1.0], [-1.0, 1.0])) == pytest.approx(2.0)


def test_read_wav_reads_float_stereo(tmp_path):
    pytest.importorskip("numpy")
    data = struct.pack("<4f", 0.25, -0.25, 0.5, -0.5)
    fmt = struct.pack("<HHIIHH", 3, 2, 48_000, 384_000, 8, 32)
    body = b"WAVEfmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", 16) + data
    path = tmp_path / "x.wav"
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)
    rate, (left, right) = c.read_wav(path)
    assert rate == 48_000 and list(left) == [0.25, 0.5] and list(right) == [-0.25, -0.5]
    path.write_bytes(b"nope")
    with pytest.raises(ValueError):
        c.read_wav(path)
