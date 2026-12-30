import arm_program_flags_trace as apft


def _program(bits: list[int], payload_len: int = 820) -> bytes:
    payload = bytearray(payload_len)
    for b in bits:
        payload[b // 8] |= 0x80 >> (b % 8)
    return bytes(apft.PAYLOAD_START) + bytes(payload)


def test_file_bits_reads_bits_47_48_49():
    assert apft.file_bits(_program([])) == {
        "cmp_global": 0,
        "dly_global": 0,
        "rvb_global": 0,
    }
    assert apft.file_bits(_program([47])) == {
        "cmp_global": 1,
        "dly_global": 0,
        "rvb_global": 0,
    }
    assert apft.file_bits(_program([48])) == {
        "cmp_global": 0,
        "dly_global": 1,
        "rvb_global": 0,
    }
    assert apft.file_bits(_program([49])) == {
        "cmp_global": 0,
        "dly_global": 0,
        "rvb_global": 1,
    }


def test_int_set_roundtrip():
    assert apft.format_int_set({1, 0, 1}) == "0;1"
    assert apft.parse_int_set("0;1") == [0, 1]
    assert apft.format_int_set(set()) == ""
    assert apft.parse_int_set("") == []


def test_format_csv_and_check_command(tmp_path, capsys):
    rows = [
        {
            "program": "P.ns4p",
            "field": "cmp_global",
            "edit_id": "0x1a9",
            "bit": 47,
            "file_bit": 1,
            "reg_index": 28,
            "reg_width": 1,
            "setter_hits": 0,
            "setter_values": "",
            "secondary_setter_hits": 0,
            "getter_hits": 0,
            "notify_hits": 0,
            "mask_hits": 2,
            "fx_unit_cells": 0,
            "fx_unit_values": "",
        },
        {
            "program": "P.ns4p",
            "field": "dly_global",
            "edit_id": "0x1ad",
            "bit": 48,
            "file_bit": 0,
            "reg_index": 29,
            "reg_width": 1,
            "setter_hits": 0,
            "setter_values": "",
            "secondary_setter_hits": 0,
            "getter_hits": 0,
            "notify_hits": 0,
            "mask_hits": 2,
            "fx_unit_cells": 0,
            "fx_unit_values": "",
        },
        {
            "program": "P.ns4p",
            "field": "rvb_global",
            "edit_id": "0x1b9",
            "bit": 49,
            "file_bit": 1,
            "reg_index": 30,
            "reg_width": 1,
            "setter_hits": 6,
            "setter_values": "1",
            "secondary_setter_hits": 0,
            "getter_hits": 6,
            "notify_hits": 0,
            "mask_hits": 2,
            "fx_unit_cells": 12,
            "fx_unit_values": "1",
        },
    ]
    csv_path = tmp_path / "trace.csv"
    csv_path.write_text(apft.format_csv(rows), encoding="utf-8")
    assert apft.main(["check", str(csv_path)]) == 0
    assert "checked 3 rows: 0 problems" in capsys.readouterr().out


def test_check_rows_reports_bad_width_and_mismatch():
    bad = [
        {
            "program": "P.ns4p",
            "field": "cmp_global",
            "file_bit": "1",
            "reg_index": "28",
            "reg_width": "2",
            "setter_values": "",
            "fx_unit_values": "",
        },
        {
            "program": "P.ns4p",
            "field": "rvb_global",
            "file_bit": "1",
            "reg_index": "30",
            "reg_width": "1",
            "setter_values": "0",
            "fx_unit_values": "0",
        },
    ]
    problems = apft.check_rows(bad)
    assert len(problems) == 3
    assert any("reg_width=2" in p for p in problems)
    assert any("setter_values=[0]" in p for p in problems)
    assert any("fx_unit_values=[0]" in p for p in problems)
