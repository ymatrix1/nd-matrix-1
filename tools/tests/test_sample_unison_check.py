"""Unit tests of `tools/sample_unison_check.py` (synthetic map chunk, no vendor data)."""

import math
import re
import struct
from pathlib import Path

import sample_unison_check as suc

ROOT = Path(__file__).resolve().parents[2]


def chunk(width=(60, 70, 80), zones=((59, 59, 0), (60, 60, 60), (61, 127, 61))):
    out = bytearray(0x526 + 16 * len(zones))
    for k in range(128):
        out[12 + 10 * k : 16 + 10 * k] = bytes([max(k - 1, 0), min(k + 1, 127), k, min(k + 1, 127)])
    out[0x510:0x513] = bytes(width)
    out[0x51D:0x520] = bytes.fromhex("0804dd")
    out[0x524:0x526] = len(zones).to_bytes(2, "big")
    for i, zone in enumerate(zones):
        out[0x526 + 16 * i : 0x529 + 16 * i] = bytes(zone)
    return bytes(out)


def word(value: float) -> int:
    return int.from_bytes(struct.pack(">f", value), "big")


def test_the_map_chunk_is_found_among_the_chunks():
    body = b"\0hdr" + struct.pack(">II", 1, 2) + b"xx" + b"\0map" + struct.pack(">II", 21, 3)
    assert suc.map_chunk(bytes(0x3C) + body + b"abc") == b"abc"


def test_voices_take_the_neighbours_the_width_and_the_detune():
    data = suc.SampleMap(chunk())
    assert abs(data.centre - 10 ** (-6 / 20)) < 1e-5
    two = data.voices(60, 2)
    assert [v[0] for v in two] == [60, 61]
    assert math.isclose(two[0][1], math.sqrt(0.85)) and math.isclose(two[1][1], math.sqrt(0.15))
    assert [v[3] for v in two] == [0.573, -0.573]
    three = data.voices(60, 3)
    assert [v[0] for v in three] == [60, 61, 59]
    assert [v[3] for v in three] == [0.0, 1.525, -1.525]
    assert suc.SampleMap(chunk(width=(0, 0, 0))).voices(60, 3)[1][3] == 0.0


def test_a_measured_voice_is_read_from_its_zone_word_and_pan_words():
    zones = [{"root": 60, "word": word(0.015)}]
    detuned = word(0.015 * 2.0 ** (-0.573 / 1200.0))
    state = [{"voice": 1, "word": detuned, "step": 123}, {"voice": 0, "word": 0, "step": 0}]
    base = 0x9242D + 0x38
    msgs = [f"0x{base + 7:x}=0x{word(0.9):x}", f"0x{base + 8:x}=0x{word(0.4):x}"]
    ((root, left, right, cents),) = suc.measured(state, msgs, zones)
    assert root == 60 and abs(left - 0.9) < 1e-6 and abs(right - 0.4) < 1e-6
    assert abs(cents - 0.573) < 0.01


def test_differences_name_what_is_off():
    want = [(60, 0.9, 0.4, 0.573)]
    assert suc.differences(want, [(60, 0.9, 0.4, 0.57)]) == "ok"
    assert suc.differences(want, [(60, 0.9, 0.4, 16.19)], offset=15.62) == "ok"
    assert "zones" in suc.differences(want, [(61, 0.9, 0.4, 0.573)])
    assert "pan" in suc.differences(want, [(60, 0.8, 0.4, 0.573)])
    assert "detune" in suc.differences(want, [(60, 0.9, 0.4, 0.0)])


def test_a_held_case_names_the_key_whose_voices_play_and_the_pitch():
    assert suc.target([60], 7) == (60, 67)
    assert suc.target([48, 53], 0) == (48, 53)
    assert suc.target([48, 55], 0) == (60, 55)
    assert suc.target([48, 55], -7) == (48, 48)
    assert suc.target([36, 72], 0) == (84, 72)


def test_held_voices_step_as_far_above_the_reference_as_the_pitch_moved():
    def state(*steps):
        return [{"step": step} for step in steps]

    reference = state(100_000, 200_000, 0)
    assert suc.pitched(reference, state(149_831, 299_662), 7) == "ok"
    assert "pitch of voice 1" in suc.pitched(reference, state(149_831, 200_000), 7)
    assert "voices" in suc.pitched(reference, state(149_831), 7)


def test_rust_map_offsets_are_the_ones_the_lle_check_reads() -> None:
    # `sample_unison_check.py` predicts the LLE's voices from these fields; the engine must read
    # the same places.
    src = (ROOT / "crates/nord-core/src/cbin/sample_unison.rs").read_text(encoding="utf-8")

    def const(name: str) -> int:
        value = re.search(rf"const {name}: \w+ = ([^;]+);", src).group(1)
        return sum(int(part.strip(), 0) for part in value.split("+")) if "<<" not in value else 0

    out = bytearray(const("BLOCK_END") + 2 + 16)
    for k in range(128):
        at = const("KEYS_AT") + const("KEY_STRIDE") * k
        out[at : at + 4] = bytes([k, 1, 2, 3])
    width_at, centre_at = const("WIDTH_AT"), const("CENTRE_AT")
    out[width_at : width_at + 3] = bytes([11, 22, 33])
    out[centre_at : centre_at + 3] = bytes.fromhex("080000")
    out[const("BLOCK_END") + 1] = 1
    got = suc.SampleMap(bytes(out))
    assert got.keys == [(k, 1, 2, 3) for k in range(128)]
    assert got.width == (11, 22, 33)
    assert got.centre == 0.5 and len(got.zones) == 1
    assert "const CENTRE_UNITY: u32 = 1 << 20;" in src
