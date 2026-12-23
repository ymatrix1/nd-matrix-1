"""`piano_layer_bus`: the solo copies, the per layer record and the layer B against A summary."""

import argparse
import json
import struct
import zlib
from pathlib import Path

import piano_layer_bus as plb


def program() -> bytes:
    """A blank `.ns4p` sized file with both piano layers enabled."""
    data = bytearray(plb.pb.CBIN_HEADER + plb.pb.PIANO_BLOCK[1])
    for bit in plb.pb.ENABLE_BIT.values():
        data[plb.pb.CBIN_HEADER + plb.pb.PIANO_BLOCK[0] + bit // 8] |= 0x80 >> bit % 8
    return bytes(data)


def enabled(data: bytes) -> list[bool]:
    return [v["enabled"] for v in plb.pb.program_piano_layers(data).values()]


def test_solo_switches_only_the_other_layer_off_and_refreshes_the_checksum():
    both = program()
    assert plb.two_layers(both)
    for layer, want in (("a", [True, False]), ("b", [False, True])):
        out = plb.solo(both, layer)
        assert enabled(out) == want and not plb.two_layers(out)
        assert len(out) == len(both)
        assert struct.unpack_from("<I", out, 0x18)[0] == zlib.crc32(out[0x2C:])


def test_commands_name_the_layer_bus_and_the_native_layer():
    args = argparse.Namespace(
        fw_dir=Path("fw"), eeprom=Path("e"), live=Path("l"), ns4b=Path("b"), smp=Path("s"),
        native=Path("n"), note=48,
    )  # fmt: skip
    for layer, bus in (("a", "0x9404e"), ("b", "0x9405a")):
        cmd = plb.lle_command(args, Path("p"), layer, Path("w"))
        assert cmd[cmd.index("--bus-tap") + 1] == bus
        assert cmd[cmd.index("--key") + 1] == "48"
        native = plb.native_command(args, Path("p"), layer, Path("o"))
        assert native == ["n", "b", "p", layer, "o", "--note", "48"]


def test_record_gap_needs_both_levels():
    level = {"held_rms_db": -20.0}
    assert plb.record("p", "a", {"held_rms_db": -32.0}, level)["gap_db"] == -12.0
    assert plb.record("p", "a", {"held_rms_db": None}, level)["gap_db"] is None
    assert plb.measure(Path("does-not-exist.f32"))["held_rms_db"] is None


def test_the_control_moves_layer_b_settings_into_layer_a():
    both = bytearray(program())
    lo = plb.pb.CBIN_HEADER + plb.pb.PIANO_BLOCK[0]
    a, b = (slice(lo + plb.BLOCK_AT[x], lo + plb.BLOCK_AT[x] + plb.BLOCK_LEN) for x in "ab")
    both[a], both[b] = b"A" * plb.BLOCK_LEN, b"B" * plb.BLOCK_LEN
    out = plb.solo(bytes(both), "m")
    assert out[a] == b"B" * plb.BLOCK_LEN and out[b] == b"B" * plb.BLOCK_LEN
    assert enabled(out) == [True, False]
    assert plb.solo(bytes(both), "a")[a] == b"A" * plb.BLOCK_LEN
    assert struct.unpack_from("<I", out, 0x18)[0] == zlib.crc32(out[0x2C:])


def test_compare_reports_identity_and_residual(tmp_path):
    b, m = tmp_path / "b", tmp_path / "m"
    for d, lle in ((b, [0.5, 0.5]), (m, [0.5, 0.25])):
        d.mkdir()
        (d / "smp_bus.f32").write_bytes(struct.pack("<2f", *lle))
        (d / "native.f32").write_bytes(struct.pack("<2f", 0.5, 0.5))
    out = plb.compare(b, m)
    assert out["native_identical"] and out["native_residual_db"] is None
    assert not out["lle_identical"]
    assert round(out["lle_residual_db"], 2) == -6.99
    assert not plb.compare(tmp_path / "x", tmp_path / "y")["lle_identical"]


def test_summary_reports_both_comparisons_and_unmeasured_programs():
    rows = [
        {"program": p, "layer": layer, "gap_db": gap}
        for p, a, b, m in (
            ("x", -12.0, -11.8, -11.8),
            ("y", -12.0, -9.0, -9.5),
            ("z", None, -9.0, None),
        )
        for layer, gap in (("a", a), ("b", b), ("m", m))
    ]
    rows[2].update(lle_identical=True, native_identical=True)
    zeros = {"frames": 8, "peak_db": None}
    rows[8].update(lle_identical=True, native_identical=True, gap_db=None, lle=zeros, native=zeros)
    text = "\n".join(plb.summary(rows, 0.1))
    assert "programs: 3\n" in text
    assert "same sound and settings: 2 measured\n  median +0.25 dB" in text
    assert "past +-0.1 dB: 1\n    y: +0.50 dB" in text
    assert "different sounds: 2 measured\n  median +1.60 dB, range +0.20 to +3.00 dB" in text
    assert "gap(m) differs from gap(a) by more than 0.01 dB: 2 of 2" in text
    assert "runs with sound (5): median -11.80 dB, range -12.00 to -9.00 dB" in text
    assert "lle b and m byte identical: 1 of 1 with sound" in text
    assert "controls silent on both sides, not counted: 1" in text
    assert "not measured: z" in text
    assert "FAILED" not in text
    for broken in ({"peak_db": None}, {"frames": 8, "peak_db": -3.0}):
        rows[8]["lle"] = broken
        bad = "\n".join(plb.summary(rows, 0.1))
        assert "not counted: 0" in bad and "FAILED capture or one side silent: z" in bad


def test_a_saved_record_is_reused_only_for_the_same_inputs(tmp_path):
    names = ("live", "native", "smp", "eeprom", "ns4b", "bank0_CODE.bin", "bank0_SRAM.bin")
    for name in names:
        (tmp_path / name).write_bytes(name.encode())
    args = argparse.Namespace(
        fw_dir=tmp_path, note=60, **{n: tmp_path / n for n in names if "." not in n}
    )
    key = plb.input_key(args, b"program")
    assert plb.input_key(args, b"program") == key
    assert plb.input_key(args, b"edited") != key
    (tmp_path / "native").write_bytes(b"rebuilt")
    assert plb.input_key(args, b"program") != key
    done = tmp_path / "record.json"
    assert plb.saved(done, key) is None
    done.write_text(json.dumps({"inputs": key, "gap_db": 1.0}), "utf-8")
    assert plb.saved(done, key)["gap_db"] == 1.0
    assert plb.saved(done, "other") is None
