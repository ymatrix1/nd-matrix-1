import pytest
from arm_piano_keyup_select import Point, points, record_index, row


def test_points_covers_every_combination_with_notes_outermost() -> None:
    got = list(points([36, 60], [20], [1, 0]))
    assert got == [Point(36, 20, 1), Point(36, 20, 0), Point(60, 20, 1), Point(60, 20, 0)]


def test_record_index_needs_a_record_boundary() -> None:
    assert record_index(0x1000 + 3 * 100, 0x1000) == 3
    for bad in (0x1000 + 50, 0x1000 - 100):
        with pytest.raises(ValueError):
            record_index(bad, 0x1000)


def test_row_prints_the_level_word_and_leaves_a_missing_voice_empty() -> None:
    point = Point(60, 90, 1)
    sound = "Piano/Electric/EP1.npno"
    assert row(sound, point, 60, 144, 0.5) == "EP1,60,90,1,60,144,0x400000"
    assert row(sound, point, 157, None, None) == "EP1,60,90,1,157,,"
