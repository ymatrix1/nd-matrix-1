"""Tests of the pure helpers of `tools/arm_clav_rockers.py` (no firmware)."""

import json
from pathlib import Path

import arm_clav_rockers as cr
import pytest

DATA = Path(__file__).resolve().parents[2] / "docs/research/data/clav-rocker-leds.json"
A, B, C = ("10", 6, 7), ("10", 5, 7), ("10", 6, 6)


def buffers(*clear: tuple[str, int]) -> dict[str, bytes]:
    out = {n: bytearray(b"\xff" * (cr.COLUMNS * w)) for n, _, w in cr.LED_BUFFERS}
    for name, bit in clear:
        out[name][bit // 8] &= ~(1 << bit % 8) & 0xFF
    return {n: bytes(b) for n, b in out.items()}


def test_lit_leds_are_the_clear_bits_by_column() -> None:
    assert cr.lit_leds(buffers()) == set()
    lit = cr.lit_leds(buffers(("10", 6 * 32 + 7), ("14", 3 * 8 + 1)))
    assert lit == {("10", 6, 7), ("14", 3, 1)}


def test_changing_drops_the_leds_on_in_every_frame() -> None:
    other = ("24", 0, 0)
    assert cr.changing([{other}, {other, A}]) == [set(), {A}]


def test_acoustic_values_name_the_three_leds() -> None:
    leds = cr.timbre_leds({0: set(), 1: {A}, 2: {B}, 3: {C}})
    assert leds == [A, B, C]
    assert cr.rockers_of({C, A}, leds) == ["soft", "brilliant"]
    with pytest.raises(ValueError, match="outside"):
        cr.rockers_of({("24", 0, 0)}, leds)
    with pytest.raises(ValueError, match="share"):
        cr.timbre_leds({0: set(), 1: {A}, 2: {A}, 3: {C}})
    with pytest.raises(ValueError, match="one LED"):
        cr.timbre_leds({0: set(), 1: {A, B}, 2: {B}, 3: {C}})


def test_steps_must_add_one_modulo_the_count() -> None:
    assert cr.check_steps([(0, 1), (1, 2), (2, 0)], 3) == [0, 1, 2, 0]
    with pytest.raises(ValueError, match="step"):
        cr.check_steps([(0, 2)], 3)
    with pytest.raises(ValueError, match="step"):
        cr.check_steps([(0, 1), (0, 1)], 3)


def test_by_value_needs_a_closed_cycle_with_stable_leds() -> None:
    cycle = [(0, set()), (1, {A}), (0, set())]
    assert cr.by_value(cycle, 2) == {0: set(), 1: {A}}
    with pytest.raises(ValueError, match="full cycle"):
        cr.by_value(cycle[:2], 2)
    with pytest.raises(ValueError, match="shows"):
        cr.by_value([(0, set()), (1, {A}), (0, {B})], 2)


def test_report_lists_every_clav_value() -> None:
    acoustic = {0: set(), 1: {A}, 2: {B}, 3: {C}}
    clav = {v: {led for i, led in enumerate((A, B, C)) if v >> i & 1} for v in range(8)}
    runs = {"acoustic": (acoustic, [0], {}, {}), "clav": (clav, [0, 1], {5: "n"}, {1: ["x"]})}
    data = cr.report(runs)
    assert [r["keq"] for r in data["clav"]] == list(range(8))
    row = {"keq": 5, "rockers": ["soft", "brilliant"], "popup_name": "n", "drawn": []}
    assert data["clav"][5] == row
    assert data["keq_sequence"] == {"acoustic": [0], "clav": [0, 1]}


def test_committed_run_is_the_binary_count_of_the_rockers() -> None:
    data = json.loads(DATA.read_text(encoding="utf-8"))
    for row in data["clav"]:
        assert row["rockers"] == [n for i, n in enumerate(cr.ROCKERS) if row["keq"] >> i & 1]
    assert len(data["clav"]) == 8


def test_committed_run_steps_by_one_and_closes_the_cycle() -> None:
    data = json.loads(DATA.read_text(encoding="utf-8"))
    for kind, piano_type in cr.TYPES.items():
        seq, count = data["keq_sequence"][kind], cr.STEPS[piano_type]
        assert cr.check_steps(list(zip(seq, seq[1:], strict=False)), count) == seq
        assert set(seq) == set(range(count)) and seq[-1] == 0
    names = [row["popup_name"] for row in data["clav"]]
    assert names[3:] == [names[3]] * 5 and len(set(names[:4])) == 4
