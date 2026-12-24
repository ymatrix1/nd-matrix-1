"""Unit tests of `tools/sample_loop_check.py` (synthetic chunks, no vendor data)."""

import struct

import pytest
import sample_loop_check as slc


def stroke_payload(w1=1000, w2=1500, w3=1064, decay=149, frames=2):
    payload = bytearray(0x44)
    payload[8] = 1
    for at, value in ((0x12, w1), (0x1B, w2), (0x24, w3)):
        payload[at : at + 4] = value.to_bytes(4, "big")
    payload[0x29:0x2B] = decay.to_bytes(2, "big")
    # frames of 64 samples at 16 bits: one header word and 32 data words each
    head = struct.pack(">I", 15 << 19 | 64)
    return bytes(payload) + (head + bytes(128)) * frames + bytes(4)


def sample(sty: bytes) -> bytes:
    out = bytearray(0x3C)
    for tag, payload in ((b"\0stk", stroke_payload()), (b"\0sty", sty)):
        out += tag + struct.pack(">II", 0, len(payload)) + payload
    return bytes(out)


def words(start, loop, length, mod, decay):
    out = {}
    for at, position in ((slc.START, start), (slc.LOOP, loop), (slc.END, loop + length)):
        out[at], out[at + 1] = divmod(position, slc.PAGE_WORDS)
    return out | {slc.START_MOD: mod, slc.DECAY: slc.decay_word(decay)}


def test_the_stroke_header_is_read_to_the_end_of_its_stream():
    s = slc.stroke(stroke_payload())
    assert (s.w1, s.w2, s.w3, s.decay) == (1000, 1500, 1064, 149)
    assert (s.header, s.end) == (17, 17 + 2 * 33)


def test_the_style_chunk_keeps_the_start_under_fast_attack():
    assert slc.fast_attack_off(sample(b"\0\1\1\2"))
    assert not slc.fast_attack_off(sample(b"\0\0\0\2"))


def test_positions_are_the_next_block_and_the_decay_word_is_one_minus_d_over_2_23():
    assert slc.aligned(1000) == 1024 and slc.aligned(1024) == 1056
    assert slc.decay_word(0) == 0xBF800000
    assert slc.decay_word(149) == 0xBF800000 - 149 * 2


def test_differences_name_what_is_off():
    s = slc.stroke(stroke_payload())
    length = s.end - (s.header + s.w3 - s.w1)
    good = words(1024, 1088, length, 1000 % 32, 149)
    assert slc.differences(good, [s], ["w1"]) == "ok"
    assert slc.differences(words(1504, 1088, length, 1500 % 32, 149), [s], ["w2"]) == "ok"
    assert "start of w2" in slc.differences(good, [s], ["w2"])
    assert "loop start" in slc.differences(words(1024, 2048, length, 8, 149), [s], ["w1"])
    assert "end" in slc.differences(words(1024, 1088, length + 1, 8, 149), [s], ["w1"])
    assert "decay" in slc.differences(words(1024, 1088, length, 8, 0), [s], ["w1"])


def test_only_a_single_layer_a_sample_is_played_with_fast_attack(tmp_path):
    path = tmp_path / "s.nsmp4"
    path.write_bytes(sample(b"\0\0"))
    case = {"sample": str(path), "samples": 1, "keys": [{"default": [{"layer": "a"}]}]}
    assert slc.jobs(case) == [(0, ("w1",)), (slc.FAST_ATK, ("w2",))]
    assert slc.jobs(case | {"samples": 2}) == [(None, ("w1", "w2"))]


def test_w2_is_counted_when_it_starts_a_frame_of_order_zero():
    # frames of 33 words: `w1 + 33` starts the second one
    on, inside = stroke_payload(w2=1033), stroke_payload(w2=1034)
    assert slc.frame_orders(on) == {0: 0, 33: 0}
    predicting = bytearray(on)
    predicting[4 * (17 + 33) + 2] |= 1 << 6  # LPC order 1 in the second frame's header
    data = bytes(0x3C)
    for payload in (on, inside, bytes(predicting)):
        data += b"\0stk" + struct.pack(">II", 0, len(payload)) + payload
    assert slc.w2_counts([data]) == (3, 2, 1)


def test_changed_names_the_words_two_runs_do_not_share():
    low = {"sy:0x1": {"0x2"}, "pno2:0xc1dcc": {"0x700"}, "fx1:0x3": {"0x4"}}
    high = {"sy:0x1": {"0x2"}, "pno2:0xc1dcc": {"0x7f00"}, "org1:0x5": {"0x6"}}
    assert slc.changed(low, high) == ["fx1:0x3", "org1:0x5", "pno2:0xc1dcc"]


@pytest.mark.parametrize("mark", ["msgs-TRUNCATED.txt", "unrouted-TRUNCATED.txt"])
def test_a_dump_the_runner_cut_off_is_refused(tmp_path, mark):
    (tmp_path / "sy.msgs").write_text("--msg 3:0x10=0x1\n--msg 4:0x10=0x2\n")
    assert slc.read_words(tmp_path) == {"sy:0x10": {"0x1", "0x2"}}
    (tmp_path / mark).write_text("7 not logged\n")
    with pytest.raises(RuntimeError, match=mark):
        slc.read_words(tmp_path)
