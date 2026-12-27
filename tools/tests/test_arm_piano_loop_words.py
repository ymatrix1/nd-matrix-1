"""Tests for the loop word check of the ARM."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import arm_piano_loop_words as tool
import smp_stream_end as se


def npno(start: int, length: int, end: int, decay: int) -> bytes:
    record = bytearray(se.STROKE_RECORD)
    struct.pack_into(">I", record, 0x24, start)
    struct.pack_into(">I", record, 0x28, length)
    struct.pack_into(">I", record, 0x0E, end)
    struct.pack_into(">h", record, 0x38, decay)
    return bytes(se.STROKE_TABLE) + bytes(record)


def script(d: int, voice: int = 0, slot: int = 0) -> dict[int, list[tuple[int, int]]]:
    base = se.voice_base(voice)
    rate = struct.unpack("<I", struct.pack("<f", 1.0 - d / se.TWO_POW_24))[0]
    request = se.REQUEST0 + se.REQUEST_STRIDE * slot
    words = [(base - 9, 1000), (base - 8, 900), (base - 7, 300)]
    return {0: [*words, (request + 5, rate), (request + 6, rate)]}


def test_voice_finds_its_record_and_agrees_with_the_law():
    row = tool.check_voice(npno(600, 300, 1000, -185), script(370), 0, 0)
    assert row["stroke"] == 0 and row["law_d"] == 370
    assert tool.agrees(row)


def test_a_wrong_rate_or_an_unknown_stroke_disagrees():
    assert not tool.agrees(tool.check_voice(npno(600, 300, 1000, -185), script(198), 0, 0))
    assert not tool.agrees(tool.check_voice(npno(500, 300, 1000, -185), script(370), 0, 0))


def test_an_unstarted_voice_is_skipped():
    assert tool.check_voice(npno(600, 300, 1000, -185), script(370), 1, 0) is None


def test_the_request_block_follows_the_strike_order_not_the_voice_number():
    row = tool.check_voice(npno(600, 300, 1000, -185), script(370, voice=13, slot=1), 13, 1)
    assert tool.agrees(row)
