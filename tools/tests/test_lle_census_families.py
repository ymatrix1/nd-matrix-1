import csv
import json
import math

import lle_census_families as fam


def row(slug, score="2.00", native="-20.0", oracle="-30.0", engines="synth", status="ok"):
    r = dict.fromkeys((*fam.KEEP, *fam.METRICS), "1.0")
    r.update(slug=slug, score=score, status=status, engines=engines, config="fw")
    r.update(native_level=native, oracle_level=oracle)
    return r


def test_layers_that_differ_are_mixed_and_a_filter_that_is_off_is_off():
    assert fam.filter_and_family(["Analog/2/Lp12/on/u3"]) == ("Lp12", "Analog/2")
    two = ["Analog/2/Lp12/off/u0", "Analog/1/Lp12/off/u0"]
    assert fam.filter_and_family(two) == ("off", "mixed")
    assert fam.filter_and_family([]) == ("", "")


def test_join_keeps_the_census_order_and_groups_count_programs_over_a_limit():
    rows = [row("b", "3.00"), row("a", "0.50"), row("piano", "4.00", engines="piano")]
    index = [{"slug": s, "synth": ["Fm/1/Hp/on/u0"]} for s in ("a", "b")]
    joined = fam.join(rows, index)
    assert [r["slug"] for r in joined] == ["b", "a", "piano"]
    table = fam.group_table(joined, "filter")
    assert table[2].startswith("| Hp | 2 | 1 |")
    assert len(table) == 3


def test_a_constant_offset_is_host_scale_and_a_scattered_one_is_not():
    steady = [row(str(i), native=str(-20 - i), oracle=str(-30 - i)) for i in range(6)]
    (found,) = fam.host_scale(steady)
    assert found["host_scale"] and found["offset"] == 10.0 and found["sd"] == 0.0
    scattered = [row(str(i), native=str(-20 - 9 * (i % 2)), oracle="-30.0") for i in range(6)]
    (found,) = fam.host_scale(scattered)
    assert not found["host_scale"] and math.isnan(found["corr"])


def test_main_writes_the_joined_csv(tmp_path, capsys):
    rows = [row("a")]
    path = tmp_path / "in.csv"
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    index = tmp_path / "index.jsonl"
    index.write_text(json.dumps({"slug": "a", "synth": ["Analog/2/Lp24/on/u0"]}) + "\n")
    out = tmp_path / "out.csv"
    assert fam.main(["--csv", str(path), "--index", str(index), "--out", str(out)]) == 0
    with out.open(newline="") as f:
        assert next(csv.DictReader(f))["family"] == "Analog/2"
    assert "| filter |" in capsys.readouterr().out
