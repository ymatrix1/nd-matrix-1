import struct
import zlib

import sample_map_gain_check as check


def chunk(tag: bytes, payload: bytes) -> bytes:
    return tag + struct.pack(">II", 1, len(payload)) + payload


def sample() -> bytes:
    table = bytearray(6 + 10 * 128)
    table[0:3] = (0x200000).to_bytes(3, "big")
    for k in range(128):
        table[6 + 10 * k : 9 + 10 * k] = (0x100000).to_bytes(3, "big")
    stroke = bytearray(0x44)
    stroke[0x39:0x3D] = struct.pack(">f", 1.5)
    head = bytes(0x3C)
    return head + chunk(b"\0map", bytes(table)) + chunk(b"\0stk", bytes(stroke))


def test_each_variant_changes_only_its_own_gain():
    data = sample()
    out = check.variants(data, 60)
    (table,) = check.chunk_offsets(data, b"\0map")
    (stroke,) = check.chunk_offsets(data, b"\0stk")
    header = int.from_bytes(out["header"][table : table + 3], "big")
    assert header == round(0x200000 * 10 ** (-12 / 20))
    key = table + 6 + 600
    assert int.from_bytes(out["key"][key : key + 3], "big") < 0x100000
    assert out["key"][table : table + 3] == data[table : table + 3]
    assert struct.unpack(">f", out["stroke"][stroke + 0x39 : stroke + 0x3D])[0] == -10.5
    crc = struct.unpack("<I", out["stroke"][24:28])[0]
    assert crc == zlib.crc32(out["stroke"][0x2C:])


def test_the_verdict_needs_both_map_gains_and_a_dead_stroke_gain():
    good = {"unchanged": -40.0, "header": -52.0, "key": -52.0, "stroke": -40.0}
    assert check.verdict(good)
    assert not check.verdict(good | {"stroke": -52.0})
    assert not check.verdict(good | {"key": -40.0})
