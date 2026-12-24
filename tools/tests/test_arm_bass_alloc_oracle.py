"""Tests of the pure parts of `arm_bass_alloc_oracle`."""

from __future__ import annotations

import arm_bass_alloc_oracle as oracle
import pytest


def test_fnv1a_matches_the_published_vectors() -> None:
    assert oracle.fnv1a(b"") == 0xCBF29CE484222325
    assert oracle.fnv1a(b"a") == 0xAF63DC4C8601EC8C


def test_stream_hash_covers_addresses_and_words_in_order() -> None:
    a = oracle.stream_hash([(1, 2), (3, 4)])
    assert a == oracle.fnv1a(bytes.fromhex("01000000020000000300000004000000"))
    assert a != oracle.stream_hash([(3, 4), (1, 2)])


def test_a_script_releases_only_held_keys_and_is_repeatable() -> None:
    events = oracle.script(3, 200, (24, 60))
    assert events == oracle.script(3, 200, (24, 60))
    held: set[int] = set()
    for down, key, gap in events:
        assert gap in oracle.GAPS
        if down:
            assert key not in held
            held.add(key)
        else:
            held.remove(key)
        assert len(held) <= oracle.HELD_MAX + 1


def test_the_golden_script_releases_only_held_keys() -> None:
    held: set[int] = set()
    for down, key, _gap in oracle.SCRIPT:
        held.add(key) if down else held.remove(key)
    assert not held


class _Model:
    def __init__(self, at: int) -> None:
        self.at, self.voices = at, []

    def key_on(self, _key: int, tick: int) -> None:
        if tick >= self.at:
            self.voices = [_Voice()]


class _Voice:
    owner, alloc, start, end, releasing, live = None, 0, 0, 0, False, True


def test_event_tick_reads_the_allocation_time_or_searches_the_model() -> None:
    empty = (None, 0, 0, 0, False, False)
    taken = (None, 77, 77, 80, False, True)
    assert oracle.event_tick([empty], [taken], 70, None, True, 36) == 77
    state = [(None, 0, 0, 0, False, True)]
    assert oracle.event_tick(state, state, 70, _Model(73), True, 36) == 73


def test_leak_runs_without_writes_before_the_event_precede_it() -> None:
    order: list[str] = []

    def leak(item: int) -> list[tuple[int, int]]:
        order.append(f"leak{item}")
        return [(item, 0)]

    def keys() -> list[tuple[int, int]]:
        order.append("keys")
        return [(9, 9)]

    calls = [(5, 0, 0), (7, 0, 1), (20, 1, 0)]
    assert oracle.merge_leak([(9, 9)], calls, 6, leak, keys) == [(0, 0), (9, 9), (1, 0), (0, 0)]
    assert order == ["leak0", "keys", "leak1", "leak0"]


def test_the_leak_golden_script_spaces_every_event() -> None:
    assert oracle.golden_events(False) == list(oracle.SCRIPT)
    spaced = oracle.golden_events(True)
    assert [e[:2] for e in spaced] == [e[:2] for e in oracle.SCRIPT]
    assert {e[2] for e in spaced} == {oracle.LEAK_GOLDEN_GAP}


def test_the_period_report_wants_whole_periods() -> None:
    assert "3 distinct ticks, gap divisor 240 ticks" == oracle.period_report(
        [100, 340, 340, 1060]
    ).removeprefix("leakage runs at ")
    assert "too few to pin it" in oracle.period_report([100, 580])
    with pytest.raises(SystemExit):
        oracle.period_report([100, 250])


def test_a_short_run_does_not_fail_the_comparison() -> None:
    for ticks in ([], [100], [100, 100]):
        assert "too few to check" in oracle.period_report(ticks)


def test_drawbar_moves_mark_the_edits_that_keep_a_position() -> None:
    moves = oracle.drawbar_moves((8, 8), oracle.DRAWBAR_STEPS)
    assert [(value, moved) for _pair, _edit, value, moved in moves] == [
        (5, True),
        (3, True),
        (0, True),
        (8, True),
        (8, True),
        (8, False),
    ]
