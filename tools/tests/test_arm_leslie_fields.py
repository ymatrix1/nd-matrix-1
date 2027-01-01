import gzip

import arm_leslie_fields as alf
import ns4_inspect
import pytest

PROGRAM = bytes(48 + 820)


def rotary(data: bytes) -> dict:
    return ns4_inspect.decode_organ_payload(data[93:228])["rotary"]


def test_patched_bits_are_the_ones_the_inspector_reads():
    got = rotary(alf.patch(PROGRAM, {"stop_mode": 1, "fast": 1, "old_speed": 3}))
    assert (got["stop_mode"], got["fast"], got["speed"]) == (True, True, "Fast")
    got = rotary(alf.patch(PROGRAM, {"fast": 1}))
    assert (got["stop_mode"], got["fast"], got["speed"]) == (False, True, "Stop")


def test_value_that_does_not_fit_is_refused():
    with pytest.raises(ValueError, match="does not fit"):
        alf.patch(PROGRAM, {"mic": 2})


def test_cases_and_their_words(tmp_path, capsys):
    program = tmp_path / "p.ns4p"
    program.write_bytes(PROGRAM)
    assert alf.main(["cases", str(program), str(tmp_path / "cases")]) == 0
    assert len(list((tmp_path / "cases").glob("*.ns4p"))) == len(alf.CASES)
    with gzip.open(tmp_path / "fast.txt.gz", "wt") as f:
        f.write("load 1 PNO 2 1 b2f25 130500 0\n")
    capsys.readouterr()
    assert alf.main(["show", str(tmp_path)]) == 0
    assert capsys.readouterr().out == "fast 0x130500 - -\n"
