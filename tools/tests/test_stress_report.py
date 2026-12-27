import json

import stress_report as sr


def take(**over) -> dict:
    t = {
        "health": {
            "non_finite": 0,
            "limited_share": 0.0,
            "tail_db": -90.0,
            "tail_prev_db": -80.0,
        },
        "sustains": False,
        "stuck_synth": 0,
        "audio_allocs": 0,
        "change_allocs": 0,
        "p999_load": 0.1,
        "worst_load": 0.2,
    }
    t.update(over)
    return t


def row(name: str, **over) -> dict:
    return {
        "entry": f"Program/Bank A/{name}.ns4p",
        "rates": {"48000": {"blocks": {"64": take(), "32": take(**over)}}},
    }


def test_clean_programs_only_rank_by_load():
    found = sr.findings([row("a")])
    assert [k for k, v in found.items() if v] == ["load"]


def test_block_differences_rank_worst_first_and_ignore_the_noise_floor():
    diff = {"peak_db": -20.0, "rel_db": -30.0, "first_frame": 5}
    quiet = dict(diff, peak_db=-140.0)
    worse = dict(diff, rel_db=-3.0)
    rows = [row("a", block_diff=diff), row("b", block_diff=quiet), row("c", block_diff=worse)]
    assert [cells[0] for _, cells in sr.findings(rows)["block"]] == ["Bank A/c", "Bank A/a"]


def test_panics_rate_changes_and_the_report(tmp_path):
    bad = row("a", stuck_synth=2)
    bad["rates"]["48000"]["blocks"]["64"] = {"panic": "boom", "at": "x.rs:1"}
    bad["rates"]["96000"] = {
        "blocks": {},
        "rate_diff": {"level_db": 7.0, "level_at_s": 1, "band_db": 1.0, "band": 2},
    }
    found = sr.findings([bad])
    assert found["panic"] and found["stuck"] and found["rate"]
    path = tmp_path / "s.jsonl"
    path.write_text(json.dumps(bad) + "\n\n", encoding="utf-8")
    text = sr.report(sr.load([str(path)]), 5)
    assert "## panic: 1 programs" in text and "boom" in text


def test_a_click_needs_a_large_step_well_above_the_ones_before():
    health = dict(take()["health"], change_step=0.9, before_step=0.05)
    loud = dict(health, before_step=0.6)
    found = sr.findings([row("a", health=health), row("b", health=loud)])
    assert [cells[0] for _, cells in found["click"]] == ["Bank A/a"]


def test_an_inaudible_band_difference_is_not_ranked():
    quiet = row("a")
    diff = {"level_db": 0.0, "level_at_s": 0, "band_db": 20.0, "band": 5, "band_dbfs": -70.0}
    quiet["rates"]["96000"] = {"blocks": {}, "rate_diff": diff}
    assert not sr.findings([quiet])["rate"]
    diff["band_dbfs"] = -20.0
    assert sr.findings([quiet])["rate"]
