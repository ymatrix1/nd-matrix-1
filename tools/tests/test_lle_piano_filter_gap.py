from __future__ import annotations

import argparse
import json
import sys

import pytest

sys.path.insert(0, "tools")
import lle_piano_filter_gap as gap  # noqa: E402


def test_the_verdict_needs_more_than_a_step() -> None:
    assert gap.verdict("7.0", "0.0") == "closer"
    assert gap.verdict("0.7", "1.7") == "further"
    assert gap.verdict("2.0", "2.1") == "same"
    assert gap.verdict("-3.0", "1.0") == "closer"
    assert gap.verdict("", "1.0") == ""


def test_a_row_carries_every_variant_and_judges_both_against_off() -> None:
    def rows(dry: str, wet: str) -> dict:
        columns = {"dry_colour": dry, "wet_colour": wet, "dry_level": "1", "wet_level": "2"}
        head = {"slug": "p", "status": "ok", "engines": "piano", "flags": ""}
        return {"p": {**head, **columns}}

    measured = {
        "off": rows("7.0", "1.0"),
        "timbre": rows("2.0", "1.0"),
        "deemph": rows("9.0", "1.0"),
        "both": rows("0.0", "2.0"),
    }
    (row,) = gap.table(measured)
    assert (row["dry_verdict"], row["wet_verdict"]) == ("closer", "further")
    assert (row["deemph_dry_colour"], row["both_dry_colour"]) == ("9.0", "0.0")


def test_a_variant_keeps_the_oracle_of_the_work_directory(tmp_path, monkeypatch) -> None:
    (tmp_path / "lle").mkdir()
    (tmp_path / "index.jsonl").write_text(json.dumps({"entry": "Program/A.ns4p"}) + "\n")
    (tmp_path / "oracle.stamp").write_text("stamp")
    seen = []

    def render(cmd: list[str], check: bool) -> None:
        seen.extend(cmd)
        (tmp_path / "filter-gap" / "both" / "render" / "native").mkdir(parents=True)

    monkeypatch.setattr(gap.subprocess, "run", render)
    ns = argparse.Namespace(bin=tmp_path, backup=tmp_path / "bk", jobs=1)
    out = gap.native_work(tmp_path, "both", gap.VARIANTS["both"], ns)
    assert seen[-2:] == gap.VARIANTS["both"]
    assert (out / "entries.txt").read_text() == "Program/A.ns4p\n"
    assert (out / "lle").resolve() == (tmp_path / "lle").resolve()
    assert (out / "oracle.stamp").read_text() == "stamp"


def test_the_os_file_is_required(tmp_path, monkeypatch) -> None:
    monkeypatch.delenv("NS4_WAVE_TABLES", raising=False)
    args = ["--work", str(tmp_path), "--backup", "bk", "--out", str(tmp_path / "o.csv")]
    with pytest.raises(SystemExit, match="NS4_WAVE_TABLES"):
        gap.main(args)


def test_the_summary_counts_piano_only_programs_the_filter_reaches() -> None:
    def row(engines: str, slug: str, off: str, both: str) -> dict:
        gaps = {f"{v}_dry_colour": off for v in gap.VARIANTS} | {"both_dry_colour": both}
        return {"engines": engines, "slug": slug, **gaps}

    rows = [
        row("piano", "a", "5.0", "0.0"),
        row("piano+synth", "b", "9.0", "9.0"),
        row("piano", "c", "9.0", "9.0"),
    ]
    index = [{"slug": "a"}, {"slug": "b"}, {"slug": "c", "oracle_limits": ["piano_to_rotary"]}]
    gap.mark_tapped(rows, index)
    got = gap.summary(rows)
    assert got["off"] == {"programs": 1, "median_db": 5.0, "within_half_db": 0, "over_4_db": 1}
    assert got["both"]["within_half_db"] == 1
