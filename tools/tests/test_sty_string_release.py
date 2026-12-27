import sty_string_release as t

# the nine bytes of the Spitfire String Quintet's block
QUINTET = ((57, 68, 91), (39, 34, 32), (53, 49, 43))


def chunk() -> bytearray:
    payload = bytearray(108)
    payload[94] = payload[95] = 1
    payload[96:105] = bytes([57, 39, 53, 68, 34, 49, 91, 32, 43])
    return payload


def test_the_curves_are_interleaved_and_gated():
    assert t.curves(bytes(chunk())) == QUINTET
    for at, value in ((94, 0), (95, 0), (95, 2)):
        payload = chunk()
        payload[at] = value
        assert t.curves(bytes(payload)) is None
    assert t.curves(bytes(92)) is None


def test_table_words_match_the_captured_ones():
    assert t.table_word(0, QUINTET) == 0xF900E700
    assert t.table_word(64, QUINTET) == 0x0400E200
    assert t.table_word(128, QUINTET) == 0x1B00E000


def test_key_terms_and_positions_match_the_run():
    assert t.key_terms(60, QUINTET) == (4, -30, -4)
    assert t.key_terms(36, QUINTET) == (-7, -25, 0)
    a, _, offset = t.key_terms(60, QUINTET)
    assert [t.position(a, offset, k) for k in (0, 53, 66, 70, 75, 100)] == [4, 4, 7, 25, 49, 64]


def test_level_law_is_the_measured_curve():
    for position, word in ((-64, 0.00198855), (4, 0.09609114), (49, 0.6948592), (64, 1.0)):
        assert abs(t.level(position) / word - 1) < 0.0015


def test_rate_words_and_probe_lines():
    assert t.rate_bits()[-64] == 0x3F6E845C
    out = "x\nprobe pno2:0xe06f0+2: peak 4.0, last [40800000 3f800000]\ny last [1]\n"
    assert t.probed(out) == [[0x40800000, 0x3F800000]]
    assert t.as_float(0x3F800000) == 1.0
    assert t.db_error(0x3F800000, 1.0) == 0.0
