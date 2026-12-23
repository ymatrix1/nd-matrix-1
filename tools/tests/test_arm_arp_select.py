"""Unit tests of the firmware arpeggiator step selector model."""

import arm_arp_select as sel
import pytest


def walk(steps: int, **fields) -> list[int]:
    return [sel.select(sel.Step(step=s, **fields))[0] for s in range(steps)]


def test_pool_counts_octaves_and_extra_keys():
    assert sel.Step(keys=3, octaves=1, extra=1).pool == 7
    assert sel.Step(keys=2, octaves=0, extra=3).pool == 4


@pytest.mark.parametrize(
    ("direction", "zig", "keys", "want"),
    [
        (sel.UP, 0, 3, [0, 1, 2, 0]),
        (sel.DOWN, 0, 3, [2, 1, 0, 2]),
        (sel.UPDOWN, 0, 4, [0, 1, 2, 3, 2, 1, 0]),
        (sel.UP, 1, 5, [0, 2, 1, 3, 2, 4, 3, 0]),
        (sel.DOWN, 1, 5, [4, 2, 3, 1]),
        (sel.UPDOWN, 1, 2, [0, 1, 0, 1]),
        (sel.UPDOWN, 1, 3, [0, 2, 0, 2]),
        (sel.UPDOWN, 1, 5, [0, 2, 1, 3, 4, 2, 3, 1, 0]),
    ],
)
def test_single_note_walks(direction, zig, keys, want):
    assert walk(len(want), direction=direction, zigzag=zig, keys=keys) == want


def test_down_up_mirrors_up_down():
    up = walk(8, direction=sel.UPDOWN, keys=4)
    assert walk(8, direction=sel.DOWNUP, keys=4) == [3 - p for p in up]


def test_random_scales_the_byte_over_the_pool():
    step = sel.Step(direction=sel.RANDOM, keys=7)
    assert sel.select(step, 0) == [0]
    assert sel.select(step, 255) == [6]


def test_generator_reseeds_and_feeds_back():
    a, b, byte = sel.next_random(0, 0)
    assert (a, b) == (0x3619636B, 0x24CE)
    assert byte == (a + b) & 0xFF
    assert sel.next_random(0, 0x80000001)[1] == 2 ^ 0x1D872B41


def test_poly_window_and_notes_match_the_capture():
    # ARM capture: keys 48 64 79, RANGE 47, one program direction Up.
    got = []
    for s in range(6):
        positions = sel.select(sel.Step(poly=1, step=s, keys=3, octaves=1, extra=1))
        got.append(sorted(sel.pool_note(p, [48, 64, 79]) for p in positions))
    assert got == [
        [48, 64, 79],
        [60, 64, 79],
        [60, 76, 79],
        [60, 76, 91],
        [72, 76, 91],
        [48, 64, 79],
    ]


def test_poly_without_room_stays_on_the_chord():
    assert sel.select(sel.Step(poly=1, step=5, keys=3)) == [0, 1, 2]


def test_grid_covers_every_mode():
    modes = {(s.direction, s.poly, s.zigzag) for s in sel.grid()}
    assert len(modes) == 5 * 2 * 2


def test_message_difference_ignores_phase_and_tick():
    a = ["load 1 PNO 2 2 0xc1396 0x0 0x1", "keys 9 PNO 2 2 0xc1396 0x0 0x1"]
    b = ["load 4 PNO 2 2 0xc1396 0x0 0x1"]
    assert sel.differing(a, a[::-1]) == []
    assert sel.differing(a, b) == [("PNO 2 2 0xc1396 0x0 0x1", 1)]
