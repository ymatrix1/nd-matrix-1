"""Unit tests for tools/arm_native_event_diff.py: mismatch classes, ranking, CSV and note."""

from __future__ import annotations

import csv
import json
from pathlib import Path

import arm_native_event_diff as d

CHORD_ON = [0.0, 0.0, 0.0]
CHORD_OFF = [700.0, 700.0, 700.0]
CHORD = [60, 64, 67]


def edges(*pairs: tuple[float, float]) -> list[dict]:
    return [{"t_ms": t, "value": v} for t, v in pairs]


# Dual Gates at 120 BPM (ARM: gate floats 1.0 at 124 ms, 0.0 at 208 ms, 1.0 at 249 ms; chord key-on
# once at 0 ms, key-off once at 700 ms) against a native half-step gate (rise 136.75, fall 199.27).
ARM_DUAL = {
    "program": "Dual Gates",
    "layers": {
        "A": {
            "voice_on_ms": CHORD_ON,
            "voice_off_ms": CHORD_OFF,
            "gate_edges": edges((124, 1), (208, 0), (249, 1), (333, 0), (374, 1)),
        }
    },
}
NAT_DUAL = {
    "program": "Dual Gates.ns4p",
    "layers": {
        "A": {
            "voice_on_ms": CHORD_ON,
            "voice_off_ms": CHORD_OFF,
            "gate_edges": edges((136.75, 1), (199.27, 0), (261.77, 1), (324.27, 0), (386.77, 1)),
        }
    },
}


def layer(**kw: object) -> dict:
    base = {"voice_on_ms": CHORD_ON, "voice_off_ms": CHORD_OFF, "gate_edges": []}
    base.update({"voice_on_note": CHORD, "voice_off_note": CHORD})
    base.update(kw)
    return base


def classes(arm: dict, nat: dict, words: set[str] | None = None) -> set[str]:
    return {m.cls for m in d.compare_layer("p", "A", arm, nat, words or set())}


def test_names_normalise_to_basename_without_extension() -> None:
    assert d.norm_name("Bank A/Dual Gates.ns4p") == "dual gates"
    assert d.norm_name("C:\\x\\Dual Gates") == "dual gates"


def test_bursts_group_a_chord_into_one_start() -> None:
    assert d.bursts([0.0, 0.4, 1.0, 250.0, 250.2]) == [0.0, 250.0]
    assert d.bursts([]) == []


def test_gate_cycles_give_period_and_high_fraction() -> None:
    periods, duties = d.gate_cycles(ARM_DUAL["layers"]["A"]["gate_edges"], 700.0)
    assert periods == [125, 125]
    assert abs(duties[0] - 84 / 125) < 1e-9


def test_gate_cycles_stop_at_the_key_off() -> None:
    periods, _ = d.gate_cycles(edges((0, 1), (50, 0), (100, 1), (150, 0), (200, 1)), 150.0)
    assert periods == [100]


def test_dual_gates_differs_only_in_gate_duty() -> None:
    found = d.compare_layer(
        "Dual Gates", "A", ARM_DUAL["layers"]["A"], NAT_DUAL["layers"]["A"], set()
    )
    assert [m.cls for m in found] == ["gate_duty"]
    assert found[0].arm == "0.672" and found[0].native == "0.500"


def test_equal_layers_have_no_mismatch() -> None:
    assert classes(layer(), layer()) == set()


def test_retriggered_voices_hit_retrigger() -> None:
    nat = layer(voice_on_ms=[0.0] * 3 + [250.0] * 3, voice_on_note=CHORD * 2)
    assert classes(layer(), nat) == {"voice_retrigger"}


def test_doubled_words_of_one_note_are_not_a_mismatch() -> None:
    arm = layer(voice_on_ms=[0.0] * 4, voice_on_note=[60, 60, 64, 67])
    assert classes(arm, layer()) == set()


def test_other_pitches_hit_note_set() -> None:
    low = [n - 12 for n in CHORD]
    assert classes(layer(voice_on_note=low), layer()) == {"note_set"}
    assert classes(layer(), layer(voice_on_ms=[], voice_on_note=[])) == {
        "note_set",
        "voice_retrigger",
    }


def test_velocity_is_compared_as_key_velocity_or_not() -> None:
    arm = layer(voice_on_vel=[0xE2] * 3)
    assert classes(arm, layer(voice_on_vel=[100] * 3)) == set()
    assert classes(arm, layer(voice_on_vel=[120] * 3)) == {"velocity"}


def arp(mode: str | None, steps: list[tuple[float, list[int]]], length: float = 80.0) -> dict:
    on = [(t, n) for t, notes in steps for n in notes]
    off = [(t + length, n) for t, n in on] + [(700.0, 0)]
    out = {
        "voice_on_ms": [t for t, _ in on],
        "voice_on_note": [n for _, n in on],
        "voice_off_ms": [t for t, _ in off],
        "voice_off_note": [n for _, n in off],
    }
    return out if mode is None else {**out, "arp_mode": mode}


STEPS = [(0.0, [60]), (125.0, [64]), (250.0, [67])]


def test_arp_steps_group_a_chord_step() -> None:
    steps = d.arp_steps(arp("Poly", [(0.0, [60, 64]), (125.0, [67])]))
    assert steps == [(0.0, frozenset({60, 64})), (125.0, frozenset({67}))]


def test_equal_arpeggios_have_no_mismatch() -> None:
    assert classes(arp(None, STEPS), arp("Up", STEPS)) == set()


def test_arp_notes_compare_by_step_index() -> None:
    other = [(0.0, [60]), (125.0, [72]), (250.0, [76])]
    assert classes(arp(None, STEPS), arp("Up", other)) == {"arp_notes"}
    assert classes(arp(None, STEPS), arp("Random", other)) == set()


def test_one_step_of_start_phase_is_not_a_note_mismatch() -> None:
    later = [(125.0, [60]), (250.0, [64]), (375.0, [67])]
    skipped = [(0.0, [64]), (125.0, [67])]
    assert classes(arp(None, STEPS), arp("Up", later)) == {"arp_start"}
    assert "arp_notes" not in classes(arp(None, skipped), arp("Up", STEPS))


def test_release_time_ignores_mono_steals() -> None:
    steal = layer(voice_on_ms=[0.0, 0.0], voice_off_ms=[0.0])
    assert d.release_time(steal) is None
    assert d.release_time(layer()) == 700.0


def test_first_arm_step_may_hold_only_the_first_key() -> None:
    first = [(0.0, [60]), (125.0, [64, 67])]
    chord = [(0.0, [60, 64, 67]), (125.0, [64, 67])]
    assert classes(arp(None, first), arp("Poly", chord)) == set()


def test_late_arp_start_and_silent_side() -> None:
    late = [(t + 125.0, n) for t, n in STEPS]
    assert classes(arp(None, STEPS), arp("Up", late)) == {"arp_start"}
    assert classes(arp(None, STEPS), arp("Up", [])) == {"arp_start"}
    assert classes(arp(None, []), arp("Up", [])) == set()


def test_arp_step_period_and_note_length() -> None:
    slow = [(0.0, [60]), (150.0, [64]), (300.0, [67])]
    assert "step_period" in classes(arp(None, STEPS), arp("Up", slow))
    assert classes(arp(None, STEPS), arp("Up", STEPS, 120.0)) == {"note_length"}


def test_step_period_needs_more_than_five_percent() -> None:
    a = layer(gate_edges=edges((0, 1), (60, 0), (125, 1)))
    ok = layer(gate_edges=edges((0, 1), (60, 0), (130, 1)))
    bad = layer(gate_edges=edges((0, 1), (60, 0), (150, 1)))
    assert "step_period" not in classes(a, ok)
    assert "step_period" in classes(a, bad)


def test_gate_cycles_on_one_side_only_count_as_step_period() -> None:
    a = layer(gate_edges=edges((0, 1), (60, 0), (125, 1)))
    assert classes(a, layer()) == {"step_period"}
    assert d.fmt(None) == "none" and d.fmt(125.02) == "125.0"


def test_key_off_time_tolerance_and_missing_off() -> None:
    assert classes(layer(), layer(voice_off_ms=[710.0] * 3)) == set()
    assert classes(layer(), layer(voice_off_ms=[800.0] * 3)) == {"key_off"}
    assert classes(layer(), layer(voice_off_ms=[])) == {"key_off"}
    # a mono steal ends a note at once; the release is the last note-off
    assert classes(layer(), layer(voice_off_ms=[0.0, 0.0, 700.0])) == set()


def test_dsp_words_without_native_counterpart_are_reported() -> None:
    arm = layer(dsp_words=["gate", "lfo"])
    assert classes(arm, layer()) == {"dsp_word_missing"}
    assert classes(arm, layer(dsp_words=["gate", "lfo"])) == set()
    assert classes(arm, layer(), {"gate", "lfo"}) == set()


def test_inactive_layers_are_skipped() -> None:
    arm = {"program": "x", "layers": {"A": layer(), "B": {}}}
    nat = {"program": "x", "layers": {"A": layer(), "B": {}}}
    found, cover = d.diff({"x": arm}, {"x": nat}, set())
    assert found == [] and cover["compared"] == 1


def test_layers_the_arm_run_did_not_measure_are_skipped() -> None:
    nat = {"program": "x", "layers": {"A": layer(), "B": layer()}}
    arm = {"program": "x", "layers": {"A": layer()}}
    assert d.diff({"x": arm}, {"x": nat}, set())[0] == []


def test_programs_without_a_native_run_are_listed() -> None:
    _, cover = d.diff({"x": ARM_DUAL, "y": ARM_DUAL}, {"x": NAT_DUAL}, set())
    assert cover["arm_only"] == ["y"] and cover["compared"] == 1


def make_mismatch(cls: str, prog: str, mag: float = 1.0) -> d.Mismatch:
    return d.Mismatch(cls, prog, "A", "1", "2", "detail", mag)


def test_ranking_orders_classes_by_programs_affected() -> None:
    found = [
        make_mismatch("gate_duty", "p1"),
        make_mismatch("gate_duty", "p2"),
        make_mismatch("key_off", "p1"),
        make_mismatch("key_off", "p1"),
        make_mismatch("velocity", "p3"),
    ]
    ranking = d.rank(found)
    assert [r[0] for r in ranking[:3]] == ["gate_duty", "key_off", "velocity"]
    assert ranking[0][1:] == (2, 2) and ranking[1][1:] == (1, 2)


def test_csv_is_sorted_by_class_rank_then_magnitude(tmp_path: Path) -> None:
    found = [
        make_mismatch("key_off", "p1", 5.0),
        make_mismatch("gate_duty", "p1", 0.2),
        make_mismatch("gate_duty", "p2", 0.4),
    ]
    out = tmp_path / "d.csv"
    d.write_csv(out, found, d.rank(found))
    rows = list(csv.DictReader(out.open(encoding="utf-8")))
    assert [r["class"] for r in rows] == ["gate_duty", "gate_duty", "key_off"]
    assert [r["program"] for r in rows] == ["p2", "p1", "p1"]
    assert rows[0]["rank"] == "1" and rows[0]["class_programs"] == "2"
    assert tuple(rows[0]) == d.CSV_COLUMNS


def test_note_has_the_required_sections_and_sorted_table() -> None:
    found = [make_mismatch("gate_duty", "p1"), make_mismatch("gate_duty", "p2")]
    md = d.render_md(
        d.rank(found), {"compared": 2, "arm_only": []}, found, "2026-11-23", "a.json", "n.json"
    )
    for head in (
        "Checked: 2026-11-23",
        "Sources:",
        "Question:",
        "## Implications",
        "## Follow-ups",
    ):
        assert head in md
    assert md.index("`gate_duty`") < md.index("`note_set`")
    assert "VERIFIED" in md and "ASSUMED" in md


def test_main_writes_csv_and_note_and_rejects_missing_files(tmp_path: Path) -> None:
    arm = tmp_path / "arm.json"
    nat = tmp_path / "nat.json"
    arm.write_text(json.dumps({"programs": [ARM_DUAL]}), encoding="utf-8")
    nat.write_text(json.dumps({"programs": [NAT_DUAL]}), encoding="utf-8")
    csv_path, md_path = tmp_path / "o.csv", tmp_path / "o.md"
    argv = ["--arm", str(arm), "--native", str(nat), "--csv", str(csv_path), "--md", str(md_path)]
    assert d.main(argv) == 0
    assert "gate_duty" in csv_path.read_text(encoding="utf-8")
    assert md_path.read_text(encoding="utf-8").startswith("# ARM vs native")
    assert d.main(["--arm", str(tmp_path / "none.json"), "--native", str(nat)]) == 1
