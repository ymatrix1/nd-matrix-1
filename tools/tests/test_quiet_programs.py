"""Pure helpers of `tools/quiet_programs.py` (no factory data)."""

import struct

import quiet_programs as q


def wav(samples):
    data = struct.pack(f"<{len(samples)}f", *samples)
    fmt = b"fmt " + struct.pack("<I", 4) + b"\0" * 4
    body = b"WAVE" + fmt + b"data" + struct.pack("<I", len(data)) + data
    return b"RIFF" + struct.pack("<I", len(body)) + body


def test_float_frames_reads_the_data_chunk():
    assert q.float_frames(wav([0.5, -0.25])) == [0.5, -0.25]


def test_peak_and_onset():
    samples = [0.0] * 96 + [0.1, 0.0]
    assert round(q.peak_db(samples), 1) == -20.0
    assert q.onset_s(samples) == 48 / q.RATE
    assert q.onset_s([0.0] * 4) is None
    assert q.peak_db([]) == q.SILENT_DB


def test_classify_separates_the_short_hold_from_quiet_programs():
    assert q.classify(-240.0, -13.0) == "hold"
    assert q.classify(-50.0, -40.0) == "quiet"
    assert q.classify(-240.0, -240.0) == "silent"
    assert q.classify(-10.0, -10.0) == "ok"
