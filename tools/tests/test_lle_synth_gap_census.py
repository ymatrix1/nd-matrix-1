"""Tests for `lle_synth_gap_census`: layer parsing, grouping, anchor and the JSON merge."""

import csv
import json

import lle_synth_gap_census as s


def census_row(slug, engines="synth", status="ok", level=11.1, colour=4.0):
    row = {"slug": slug, "engines": engines, "status": status, "flags": ""}
    for side in s.SIDES:
        row.update({f"{side}_{m}": "" for m in s.METRICS})
        if status == "ok":
            row.update({f"{side}_{m}": "1.0" for m in s.METRICS})
            row[f"{side}_level"] = str(level)
            row[f"{side}_colour"] = str(colour)
    return row


def index_row(slug, layers, engines=("synth",)):
    return {
        "slug": slug,
        "entry": f"Program/Bank A/{slug}.ns4p",
        "engines": list(engines),
        "synth": layers,
    }


def test_parse_layer_reports_a_switched_off_filter_as_off():
    assert s.parse_layer("Fm/15/BandPass/on/u2") == {
        "osc": "Fm",
        "wave": 15,
        "filter": "BandPass",
        "unison": 2,
    }
    assert s.parse_layer("Analog/0/Lp24/off/u0")["filter"] == "off"


def test_common_marks_disagreeing_layers():
    assert s.common(["Lp12", "Lp12"]) == "Lp12"
    assert s.common(["Lp12", "Lp24"]) == s.MIXED
    assert s.common([]) == ""


def test_program_row_takes_the_anchor_off_the_level_only():
    row = s.program_row(index_row("a", ["Analog/0/Lp24/on/u1"]), census_row("a"))
    assert row["dry_level"] == "1.0"
    assert row["dry_colour"] == "4.0"
    assert (row["filter"], row["osc"], row["unison"]) == ("Lp24", "Analog", "yes")
    silent = s.program_row(index_row("b", []), census_row("b", status="oracle_silent"))
    assert silent["dry_level"] == "" and not s.clean(silent)


def test_groups_use_only_clean_rows_and_pick_a_single_layer_representative():
    lp = "Analog/0/Lp24/on/u0"
    rows = [
        s.program_row(index_row("near", [lp, lp]), census_row("near", level=12.1)),
        s.program_row(index_row("one", [lp]), census_row("one", level=13.1)),
        s.program_row(index_row("high", [lp]), census_row("high", level=20.1)),
        s.program_row(index_row("mix", [lp], ("piano", "synth")), census_row("mix", "piano+synth")),
    ]
    g = s.groups(rows, "filter")["Lp24"]
    assert g["programs"] == 3
    assert g["dry"]["level"] == 3.0
    assert g["representative"]["entry"].endswith("one.ns4p")
    table = s.markdown({"Lp24": g}, "filter")
    assert "| Lp24 | 3 | 3.0 |" in table[2]


def test_main_writes_the_csv_and_keeps_the_rest_of_the_json(tmp_path):
    lines = [
        index_row("a", ["Fm/1/Hp24/on/u0"]),
        {"slug": "p", "entry": "p", "engines": ["piano"], "synth": []},
    ]
    (tmp_path / "index.jsonl").write_text("".join(json.dumps(x) + "\n" for x in lines))
    census = tmp_path / "census.csv"
    with census.open("w", newline="") as f:
        row = census_row("a")
        w = csv.DictWriter(f, list(row))
        w.writeheader()
        w.writerow(row)
    doc = tmp_path / "census.json"
    doc.write_text(json.dumps({"schema": 1, "lanes": [1]}))
    out = tmp_path / "out.csv"
    args = ["--work", str(tmp_path), "--census", str(census), "--out", str(out)]
    assert s.main([*args, "--json", str(doc), "--checked", "d", "--base", "b"]) == 0
    got = json.loads(doc.read_text())
    assert got["lanes"] == [1]
    assert got["synth_full_sound"]["programs"] == 1
    assert got["synth_full_sound"]["by_osc"]["Fm"]["programs"] == 1
    with out.open(newline="") as f:
        assert [r["filter"] for r in csv.DictReader(f)] == ["Hp24"]
