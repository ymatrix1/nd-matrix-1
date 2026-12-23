import io
import json
import zipfile

import arm_program_globals as apg
import arm_program_perf as app


def program(bits: list[int], payload_len: int = 820) -> bytes:
    payload = bytearray(payload_len)
    for b in bits:
        payload[b // 8] |= 0x80 >> (b % 8)
    return bytes(apg.PAYLOAD_START) + bytes(payload)


def backup(tmp_path, programs: dict[str, bytes]):
    path = tmp_path / "b.ns4b"
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for name, data in programs.items():
            z.writestr(name, data)
    path.write_bytes(buf.getvalue())
    return path


def test_reverb_global_is_read_at_bit_49():
    assert apg.file_values(program([49])) == {"rvb_global": [1]}
    assert apg.file_values(program([48])) == {"rvb_global": [0]}


def test_compare_needs_a_recalled_value_equal_to_the_file():
    want = {"rvb_global": [1]}
    assert apg.compare(want, {"rvb_global": [1]}) == []
    assert apg.compare(want, {"rvb_global": [0]})
    assert apg.compare(want, {"rvb_global": []})


def test_check_command_reports_matches_and_mismatches(tmp_path, capsys):
    path = backup(tmp_path, {"A.ns4p": program([49])})
    results = tmp_path / "r.json"
    results.write_text(json.dumps({"programs": {"A.ns4p": {"rvb_global": [1]}}}))
    assert apg.main(["check", str(path), str(results)]) == 0
    assert "1 of 1 programs" in capsys.readouterr().out
    results.write_text(json.dumps({"programs": {"A.ns4p": {"rvb_global": [0]}}}))
    assert apg.main(["check", str(path), str(results)]) == 1
    assert "MISMATCH" in capsys.readouterr().out


def test_select_takes_every_flagged_program_and_a_sample_of_the_rest():
    off, on = program([]), program([49])
    programs = {f"P{i:02d}": off for i in range(25)} | {"Z": on}
    assert apg.select(programs, "flagged") == ["P00", "P12", "P24", "Z"]
    assert len(apg.select(programs, "all")) == 26


def test_result_line_parsing():
    assert apg.parse_result_line('RESULT {"a": 1}') == {"a": 1}
    assert apg.parse_result_line("boot: pc=0") is None


def test_perf_values_and_selection():
    default = program([app.SYNTH + b + o for b in app.SYNTH_BLOCKS for o in (66, 70, 134)])
    held = program([app.SYNTH + 207])
    assert not app.nondefault(default)
    assert app.nondefault(held)
    assert app.file_values(held)["kb_hold"] == [1]
    programs = {f"P{i:02d}": default for i in range(25)} | {"Z": held}
    assert app.select(programs, "nondefault") == ["P00", "P12", "P24", "Z"]
    assert len(app.select(programs, "all")) == 26


def test_perf_compare_is_per_layer_and_ignores_order_for_program_wide_ids():
    want = app.file_values(program([app.SYNTH + 248 + 66, app.SYNTH + 207]))
    got = {k: list(v) for k, v in want.items()}
    assert app.compare(want, got) == []
    got["synth_pstick"] = [0, 1, 0]
    assert app.compare(want, got) == ["synth_pstick: recalled [0, 1, 0] != file [1, 0, 0]"]


def test_perf_check_command(tmp_path, capsys):
    data = program([app.SYNTH + 207])
    path = backup(tmp_path, {"A.ns4p": data})
    results = tmp_path / "r.json"
    results.write_text(json.dumps({"programs": {"A.ns4p": app.file_values(data)}}))
    assert app.main(["check", str(path), str(results)]) == 0
    assert "1 of 1 programs" in capsys.readouterr().out
