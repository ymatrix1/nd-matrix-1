"""Unit tests of `tools/sample_loop_check.py` (synthetic chunks, no vendor data)."""

import json
import re
import struct
from pathlib import Path

import pytest
import sample_loop_check as slc

ROOT = Path(__file__).resolve().parents[2]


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


def dumped(sy, key_word, decay="0xbf800000"):
    words = {"pno2:0xc1dcc": [key_word]}
    if decay:
        words["sy:0x92432"] = [decay]
    return list(sy), words


def test_a_release_that_sends_the_sample_chip_nothing_is_ok():
    held, released = dumped(["a", "a", "b"], "0x1"), dumped(["a", "a", "b"], "0x2")
    line = slc.release_line("s", held, released)
    assert line == "s: ok, decay word 0xbf800000, at release only pno2:0xc1dcc"


def test_a_message_more_for_the_sample_chip_is_reported():
    held, released = dumped(["a", "b"], "0x1"), dumped(["a", "b", "b"], "0x2")
    assert "sample chip is sent something else: b" in slc.release_line("s", held, released)


def test_two_writes_to_the_sample_chip_in_another_order_are_reported():
    held, released = dumped(["a", "b"], "0x1"), dumped(["b", "a"], "0x2")
    line = slc.release_line("s", held, released)
    assert "something else: the same messages in another order" in line


@pytest.mark.parametrize(("word", "ok"), [("org1:0xc1dcd", True), ("pno2:0x100", False)])
def test_a_release_may_change_only_the_key_words(word, ok):
    held, released = dumped(["a"], "0x1"), dumped(["a"], "0x2")
    released[1][word] = ["0x5"]
    line = slc.release_line("s", held, released)
    assert (": ok," in line) is ok
    assert (f"more than the key words: {word}" in line) is not ok


@pytest.mark.parametrize(
    ("held", "released"),
    [
        (dumped(["a"], "0x1"), dumped(["a"], "0x1")),
        (dumped([], "0x1"), dumped([], "0x2")),
        (dumped(["a"], "0x1", decay=None), dumped(["a"], "0x2", decay=None)),
    ],
)
def test_a_release_that_cannot_be_judged_is_skipped(held, released):
    assert ": skipped" in slc.release_line("s", held, released)


@pytest.mark.parametrize(("key_words", "status"), [(("0x1", "0x2"), 0), (("0x1", "0x1"), 1)])
def test_the_release_check_needs_one_judged_case(tmp_path, monkeypatch, key_words, status):
    case = {"slug": "s", "program": str(tmp_path / "p"), "samples": 1}
    case["keys"] = [{"default": [{"layer": "a"}]}]
    (tmp_path / "p").write_bytes(b"")
    cases = tmp_path / "cases.jsonl"
    cases.write_text(json.dumps(case) + "\n")

    def play(binary, lle_dir, case, program, velocity, ticks, release=None, reader=None):
        return dumped(["a"], key_words[release is not None])

    monkeypatch.setattr(slc, "play", play)
    assert slc.main([str(cases), str(tmp_path), "--release", "6"]) == status


def test_the_writes_keep_their_order_and_repeats(tmp_path):
    (tmp_path / "pno2.msgs").write_text("--msg 3:0x10=0x0\n--msg 4:0x10=0x5\n--msg 5:0x10=0x0\n")
    assert slc.read_writes(tmp_path) == {"pno2:0x10": ["0x0", "0x5", "0x0"]}
    assert slc.read_words(tmp_path) == {"pno2:0x10": {"0x0", "0x5"}}


def test_an_extra_write_of_an_old_value_at_release_is_reported():
    held, released = dumped(["a"], "0x1"), dumped(["a"], "0x2")
    held[1]["pno2:0x100"] = ["0x0", "0x5"]
    released[1]["pno2:0x100"] = ["0x0", "0x5", "0x0"]
    line = slc.release_line("s", held, released)
    assert "more than the key words: pno2:0x100" in line


def test_a_repeated_sample_chip_write_is_not_skipped_as_unseen():
    held, released = dumped(["a"], "0x1"), dumped(["a", "a"], "0x1")
    assert "something else: a" in slc.release_line("s", held, released)


@pytest.mark.parametrize("count", ["0", "-1"])
def test_a_release_count_must_be_positive(tmp_path, count):
    with pytest.raises(SystemExit):
        slc.main([str(tmp_path / "c"), str(tmp_path), f"--release={count}"])


def test_writes_on_pno_core_1_are_counted_and_allowed():
    held, released = dumped(["a"], "0x1"), dumped(["a"], "0x2")
    released[1]["pno1:0x95802"] = ["0x0"]
    line = slc.release_line("s", held, released)
    assert line.endswith("at release only pno2:0xc1dcc, 1 words on PNO core 1")
    assert ": ok," in line


def test_rust_stroke_offsets_are_the_ones_the_lle_check_reads() -> None:
    # `sample_loop_check.py` compares the LLE's loop words with its own reading of the stroke
    # header; the engine must read the same places.
    src = (ROOT / "crates/nord-core/src/cbin/sample.rs").read_text(encoding="utf-8")

    def offset(name: str) -> int:
        return int(
            re.search(rf"let {name} = \w+::from_be_bytes\(\[payload\[(0x\w+)\]", src).group(1), 16
        )

    payload = bytearray(stroke_payload(w1=0, w2=0, w3=0, decay=0))
    for name, value in (("w1", 1000), ("w2", 1500), ("w3", 1064)):
        payload[offset(name) : offset(name) + 4] = value.to_bytes(4, "big")
    payload[offset("decay") : offset("decay") + 2] = (149).to_bytes(2, "big")
    got = slc.stroke(bytes(payload))
    assert (got.w1, got.w2, got.w3, got.decay) == (1000, 1500, 1064, 149)
