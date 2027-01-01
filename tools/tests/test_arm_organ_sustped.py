import re

import arm_organ_sustped as aos

PROGRAM = bytes(48 + 820)


def test_patch_sets_the_layer_bits_and_nothing_else():
    out = aos.patch(PROGRAM, (1, 0))
    assert sum(bin(b).count("1") for b in out) == 1
    assert out[93 + 20] == 0x80
    assert aos.patch(PROGRAM, (0, 1))[93 + 51] == 0x80


def test_verdict_wants_the_hold_only_with_the_layer_a_bit():
    assert aos.verdict((1, 0), (1, 0), 0, 75)
    assert not aos.verdict((1, 0), (1, 0), 75, 0)
    assert aos.verdict((0, 1), (0, 1), 75, 0)
    assert not aos.verdict((0, 0), (0, 0), 0, 75)
    assert not aos.verdict((0, 0), (1, 0), 75, 0)


def test_bits_match_the_rust_doc_comments():
    text = aos.ORGAN_PRESET_RS.read_text(encoding="utf-8")
    stated = re.findall(r"organ layer [AB] bit `\+16` = `(\d+)`", text)
    assert tuple(int(b) for b in stated) == aos.BITS


def test_bits_are_read_from_the_rust_decoder(tmp_path):
    source = tmp_path / "organ_preset.rs"
    source.write_text(
        "fn unpack_organ_layer_block(r, base) {\n"
        "    r.set_bit_pos(base + 3)?;\n"
        "    let octave = decode_signed(r.read_bits(2)?, 2);\n"
        "    let sustain_enable = r.read_bool()?;\n"
        "}\n"
        "unpack_organ_layer_block(&mut r, 10)?; unpack_organ_layer_block(&mut r, 20)?;\n",
        encoding="utf-8",
    )
    assert aos.rust_bits(source) == (15, 25)
