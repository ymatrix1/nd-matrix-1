import struct

import fx_stage_order as order
import lle_fx_bus as bus
import pytest

DELAY, NEXT = 0x1206B0, 0x123ABE


def records() -> dict[int, int]:
    a, b = 0xB6400, 0xB6440
    return {a: DELAY, a + 1: 0xC0470, a + 3: b + order.DISPATCH, b: NEXT, b + 1: 0xC0470}


def test_the_record_after_a_delay_is_listed_with_both_inputs():
    assert bus.delay_links(records()) == [(DELAY, 0xC0470, NEXT, 0xC0470)]
    assert bus.delay_links({0xB6400: DELAY}) == []


def test_links_reads_the_post_files(tmp_path, capsys):
    posts = "".join(f"0 0x{a:X} {v:08X} 0\n" for a, v in records().items())
    (tmp_path / "pno-key_9_fx1_posts.txt").write_text(posts)
    assert bus.main(["links", str(tmp_path / "pno-key_9")]) == 0
    assert capsys.readouterr().out == "fx1 delay 0x1206b0 in 0xc0470 -> 0x123abe in 0xc0470\n"


def float_wav(samples: list[float]) -> bytes:
    body = struct.pack(f"<{len(samples)}f", *samples)
    fmt = struct.pack("<HHIIHH", 3, 2, 43402, 0, 8, 32)
    head = b"RIFF" + struct.pack("<I", 36 + len(body)) + b"WAVEfmt " + struct.pack("<I", 16)
    return head + fmt + b"data" + struct.pack("<I", len(body)) + body


def test_the_gain_is_the_host_peak_over_the_loudest_bus(tmp_path, capsys):
    words = [0.0] * 16
    words[1], words[9] = -0.5, 0.25
    text = " ".join(struct.pack(">f", v).hex() for v in words)
    trace = f"0 dm fx1 0xc0458: {text}\n1 dm fx1 0xc0458: {'7fc00000 ' * 16}\n"
    assert bus.bus_peaks(trace) == {0xC0458: 0.5, 0xC0460: 0.25}
    (tmp_path / "t").write_text(trace)
    (tmp_path / "h.wav").write_bytes(float_wav([0.0, -0.125]))
    assert bus.main(["gain", str(tmp_path / "t"), str(tmp_path / "h.wav")]) == 0
    assert "host / loudest bus 0.2500" in capsys.readouterr().out
    with pytest.raises(ValueError):
        bus.float_wav_peak(b"RIFF" + b"\0" * 20)


def test_the_output_ratio_is_the_host_over_the_master_word_and_the_native_peak(tmp_path, capsys):
    assert bus.MASTER == pytest.approx(0.1866, abs=1e-4)
    assert bus.bus_over_output(bus.MASTER, 2.0) == pytest.approx(0.5)
    with pytest.raises(ValueError):
        bus.bus_over_output(0.1, 0.0)
    (tmp_path / "h.wav").write_bytes(float_wav([0.0, bus.MASTER / 4]))
    (tmp_path / "n.wav").write_bytes(float_wav([-0.5, 0.0]))
    assert bus.main(["scale", str(tmp_path / "h.wav"), str(tmp_path / "n.wav")]) == 0
    assert "bus/final-output 0.5000" in capsys.readouterr().out
