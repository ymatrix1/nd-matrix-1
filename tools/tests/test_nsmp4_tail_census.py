import struct
import subprocess

import nsmp4_tail_census as tc


def nsmp4(selectors, marker=0):
    data = bytearray(0x3C)
    hdr = bytes([marker]) * 4
    data += b"\x00hdr" + struct.pack(">II", 1, len(hdr)) + hdr
    for s in selectors:
        stk = bytearray(0x44)
        stk[tc.TAIL_OFFSET] = s
        data += tc.STK + struct.pack(">II", 1, len(stk)) + stk
    return bytes(data)


def test_scan_counts_strokes_and_mixed_instruments():
    got = tc.scan([nsmp4([2, 2]), nsmp4([0, 1])])
    assert got == {"instruments": 2, "strokes": {0: 1, 1: 1, 2: 2}, "mixed": 1}


def test_sent_pair_takes_the_first_word_of_each_address():
    msgs = "--msg 1358:0x92420=0x3f128f5c\n--msg 1358:0x92421=0xbedae148\n--msg 9:0x92420=0x0\n"
    assert tc.sent_pair(msgs) == tc.PAIRS[2]
    assert tc.sent_pair("--msg 1:0x92420=0x0\n") is None


def test_predicting_bytes_finds_the_selector_and_not_a_constant():
    rows = [(nsmp4([s]), tc.PAIRS[s]) for s in (0, 1, 2)]
    assert tc.predicting_bytes(rows) == [("stk", tc.TAIL_OFFSET)]
    assert tc.predicting_bytes([]) == []


def test_check_needs_a_program():
    ns = tc.parser().parse_args(["scan", "--backup", "b.ns4b"])
    assert ns.func is tc.cmd_scan


def test_a_failed_run_fails_the_check_unless_the_sample_has_no_zone():
    samples = [nsmp4([2]), nsmp4([0])]
    good = (tc.PAIRS[2], None)
    no_zone = (None, "exit 1: no zone for note 60 velocity 100")
    lines, ok = tc.judge(samples, [good, no_zone])
    assert ok and "no zone for the note 1, failed 0" in lines[0]
    for other in [(None, "exit 101: panicked"), (None, None)]:
        lines, ok = tc.judge(samples, [good, other])
        assert not ok and lines[1].startswith("sample 1: ")


def test_run_one_reports_the_exit_status(tmp_path, monkeypatch):
    monkeypatch.setattr(tc.fc, "build_world", lambda *a: None)
    monkeypatch.setattr(tc.fc, "oracle_config", lambda *a: ["--ticks", "1"])
    failed = subprocess.CompletedProcess([], 1, "", "boom")
    monkeypatch.setattr(tc.subprocess, "run", lambda *a, **k: failed)
    got = tc.run_one(tmp_path, tmp_path, tmp_path, tmp_path / "000.nsmp4", tmp_path)
    assert got == (None, "exit 1: boom")
