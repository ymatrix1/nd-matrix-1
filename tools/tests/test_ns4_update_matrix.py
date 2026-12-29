"""Tests for tools/ns4_update_matrix.py (synthetic reports only)."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import ns4_update_matrix as matrix

OLD = "version 144\nboot fail: not found\nwave_tables 46\n"
NEW = "version 168\nboot ok\nwave_tables 46\ndsp_image1 10 B fnv1a64 00ff\n"


def fake(path: Path) -> dict[str, str]:
    return matrix.parse_report(OLD if "1.44" in path.name else NEW)


def test_report_lines_become_rows_and_bare_words_are_skipped():
    assert matrix.parse_report("boot ok\njunk\nfonts 18\n") == {"boot": "ok", "fonts": "18"}


def test_columns_are_ordered_by_version_and_failures_are_marked():
    results = matrix.collect([Path("v1.68.zip"), Path("v1.44.zip")], fake)
    assert [label for label, _ in results] == ["v1.44", "v1.68"]
    table = matrix.markdown(results)
    assert "| Check | v1.44 | v1.68 |" in table
    assert "| `boot` | **fail** | ok |" in table
    assert "| `dsp_image1` | - | 00ff |" in table


def test_identity_rows_are_not_checks():
    assert matrix.failures({"version": "144", "boot": "fail: x", "fonts": "18"}) == ["boot"]
    assert matrix.failures({"error": "unreadable"}) == ["error"]


def test_a_file_without_a_version_is_labelled_by_name():
    assert matrix.version_label({}, Path("odd.exe")) == "odd"


def test_csv_holds_reasons_without_local_paths(tmp_path):
    reason = "fail: /home/x/.reference/Update Nord Stage 4 OS v1.44.zip: not supported"
    out = tmp_path / "m.csv"
    matrix.write_csv([("v1.44", {"vox": reason})], out)
    assert out.read_text(encoding="utf-8") == "check,v1.44\nvox,fail: not supported\n"


def test_updates_are_found_by_name_and_suffix(tmp_path):
    for name in ["Update Nord Stage 4 OS v1.68.zip", "os1.66.zip", "bank.ns4b", "notes.zip"]:
        (tmp_path / name).write_bytes(b"")
    assert [p.name for p in matrix.find_updates(tmp_path)] == [
        "Update Nord Stage 4 OS v1.68.zip",
        "os1.66.zip",
    ]
    assert matrix.find_updates(tmp_path / "missing") == []


def test_main_needs_files_and_the_binary(tmp_path, capsys):
    f = tmp_path / "Update Nord Stage 4 OS v1.68.zip"
    f.write_bytes(b"")
    assert matrix.main([str(f), "--binary", str(tmp_path / "none")]) == 2
    assert "build os-update-status" in capsys.readouterr().err


def test_a_refused_file_gives_an_error_row(tmp_path):
    rows = matrix.run_status(tmp_path / "x.zip", Path(sys.executable))
    assert "error" in rows


def test_an_unreadable_file_fails_the_gate_even_beside_a_passing_newest(capsys):
    def status(path: Path) -> dict[str, str]:
        return {"error": "truncated"} if "bad" in path.name else fake(path)

    results = matrix.collect([Path("v1.68.zip"), Path("bad.zip")], status)
    assert matrix.gate(results) == 1
    assert "could not read: bad" in capsys.readouterr().err
    assert matrix.gate(matrix.collect([Path("v1.68.zip")], status)) == 0
    assert matrix.gate(matrix.collect([Path("v1.44.zip")], status)) == 1


def test_short_update_names_are_scrubbed_too():
    assert matrix.scrub("fail: /r/.reference/os1.44.zip: nope") == "fail: nope"


def test_the_order_does_not_follow_the_case_folding_of_windows_paths(tmp_path, monkeypatch):
    for name in ["os1.66.zip", "Update Nord Stage 4 OS v1.68.zip"]:
        (tmp_path / name).write_bytes(b"")
    folded = lambda a, b: str(a).lower() < str(b).lower()  # noqa: E731
    monkeypatch.setattr(type(tmp_path), "__lt__", folded)
    assert [p.name[0] for p in matrix.find_updates(tmp_path)] == ["U", "o"]
