"""Tests of the B3 Bass allocator model (`organ_bass_alloc`), without the firmware."""

from __future__ import annotations

import struct
from pathlib import Path

import organ_bass_alloc as oa

DATA = Path(__file__).resolve().parents[2] / "docs" / "research" / "data"
# made up taper bytes, no firmware values (D128)
TAPER = [[20 + (k // 12 + 3 * p) % 40 for p in range(8)] for k in range(85)]


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for byte in data:
        h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def tables() -> oa.Tables:
    return oa.Tables(
        c=[200] * oa.WHEELS,
        b=[50] * oa.WHEELS,
        contact=[[40 * k for k in range(9)] for _ in range(17)],
        release_delay=[23 * k + 5 for k in range(9)],
        curve=[60 + min(n, 40) for n in range(100)],
        soft_shift=[-2] * 15,
        soft_base=[s << 21 for s in range(15)],
        attack=[(0, 70 + i, 0x7F, 3, 0) for i in range(7)],
        release=[(0, 10 + i, 0x7F00, 3, 8) for i in range(15)],
        level_scale=[0, 600, 500, 400, 384, 320, 300, 290, 280, 270],
        taper=TAPER,
    )


def bass() -> oa.Bass:
    keys = oa.read_keys(DATA / "bass-real-keys.csv", TAPER)
    return oa.Bass(tables(), keys, oa.levels(8, 8))


def test_q23_word_is_the_float_of_the_fixed_point_value() -> None:
    for value in (0, 1, -1, 99360, -100137, 1 << 23):
        assert oa.q23_word(value) == struct.unpack("<I", struct.pack("<f", value / 2**23))[0]


def test_tables_are_read_from_their_offsets() -> None:
    code = bytearray(0x2C0000)
    code[oa.WHEEL_PAIRS + 2 * 12 : oa.WHEEL_PAIRS + 2 * 12 + 2] = bytes((255, 51))
    struct.pack_into("<I", code, oa.CONTACT + 4 * 9, 38)
    struct.pack_into("<i", code, oa.SOFT_SHIFT, -2)
    struct.pack_into("<5I", code, oa.ATTACK + 20, 0, 75, 0x7F00, 7, 8)
    struct.pack_into("<I", code, oa.TAPER + 4 * (oa.TAPER_PARTIALS + 3), 13)  # key 25, partial 3
    t = oa.Tables.read(bytes(code))
    assert (t.c[12], t.b[12]) == (255, 51)
    assert t.contact[1][0] == 38 and t.soft_shift[0] == -2
    assert t.attack[1] == (0, 75, 0x7F00, 7, 8)
    assert t.taper[1][3] == 13


def test_the_soft_clip_shifts_the_fraction_and_clips() -> None:
    t = tables()
    assert t.soft_clip(400) == 100
    assert t.soft_clip((1 << 23) + 400) == (1 << 21) + 100
    assert t.soft_clip(oa.CLIP) == oa.CLIPPED


def test_every_key_has_two_and_six_partials() -> None:
    keys = oa.read_keys(DATA / "bass-real-keys.csv", TAPER)
    assert sorted(keys) == list(range(24, 109))
    for partials in keys.values():
        assert [p.item for p in partials] == [0, 0, 1, 1, 1, 1, 1, 1]
    assert keys[36][0] == oa.Partial(item=0, entry=0, wheel=12, taper=TAPER[12][0])


def test_the_positions_file_holds_no_values() -> None:
    lines = (DATA / "bass-real-keys.csv").read_text().splitlines()
    assert lines[0] == "key,entry,wheel,window,index"
    assert all(v.isdigit() for line in lines[1:] for v in line.split(","))
    assert not (DATA / "bass-real-levels.csv").exists()


def test_levels_add_the_two_truncated_drawbar_parts() -> None:
    assert oa.levels(0, 0) == [[0, 0], [0] * 6]
    raw = struct.pack(
        "<648I", *(v for a in range(9) for b in range(9) for item in oa.levels(a, b) for v in item)
    )
    # check value of the 648 captured levels, the same as the Rust test
    assert fnv1a64(raw) == 0xE4AE6930FB2F6CF2


def test_key_on_and_off_use_the_same_voices_and_return_the_sums_to_zero() -> None:
    m = bass()
    on = m.key_on(36, 1_000_000)
    owners = [v.owner for v in m.voices]
    assert sum(o is not None for o in owners) == 8
    assert on and m.key_on(36, 1_000_001) == []
    off = m.key_off(36, 2_000_000)
    assert [v.owner for v in m.voices] == owners
    assert all(v.releasing for v in m.voices if v.owner)
    assert m.total == [0, 0] and off
    assert m.key_off(36, 2_000_001) == []


def test_a_release_before_the_start_only_silences_the_voice() -> None:
    m = bass()
    m.key_on(36, 1_000_000)
    off = m.key_off(36, 1_000_001)
    cancelled = [v for v in m.voices if v.owner and not v.live]
    assert cancelled
    assert sum(word == oa.IDLE for _a, word in off) >= len(cancelled)


def test_a_full_pool_steals_the_newest_allocation() -> None:
    m = bass()
    for i, key in enumerate((36, 48, 60)):
        m.key_on(key, 1_000_000 + i)
    held = [v.owner[1] for v in m.voices if v.owner]
    assert len(held) == 20 and held.count(36) == 8


def test_a_level_change_rewrites_both_windows_and_gains_without_voices() -> None:
    m = bass()
    assert m.set_levels([[1, 1], [1] * 6]) == []
    m = bass()
    m.key_on(36, 1_000_000)
    voices = [(v.owner, v.alloc) for v in m.voices]
    levels = oa.levels(0, 8)
    out = m.set_levels(levels)
    assert len(out) == 56 + 68 + 2
    assert [a for a, _w in out[:2]] == [oa.WINDOW[0], oa.WINDOW[0] + 1]
    assert out[56] == (oa.G_WORD[0], 0) and out[-1][0] == oa.G_WORD[1]
    assert [(v.owner, v.alloc) for v in m.voices] == voices


def test_the_leakage_sums_the_sources_of_its_mode_and_the_key_words_carry_it() -> None:
    model = bass()
    # made up matrix: every source leaks 8 into every destination
    model.tables.leak = bytes([8]) * (oa.LEAK_ROWS * oa.LEAK_COLUMNS)
    model.key_on(36, 0)
    total = sum(model.acc[0].values())
    assert model.leakage(0, 24) == (8 * total) >> 14  # reaches down to wheel 12
    model.mode = oa.VINTAGE2
    assert model.leakage(0, 24) == (8 * total) >> 12
    # Vintage 1 reaches down 12 wheels only
    model.mode = oa.VINTAGE1
    low = sum(v for at, v in model.acc[0].items() if at >= 55 - 12)
    assert model.leakage(0, 55) == (8 * low) >> 14

    first = model.leak(0)
    assert first and first == sorted(first)
    assert model.leak(0) == [], "only changed words are sent"
    # a sounding wheel carries its sum plus the leak, a silent one the leak alone
    sounding, silent = oa.WINDOW[0] + 24, oa.WINDOW[0] + 25
    assert (sounding, oa.q23_word(model.acc[0][24] + model.leaked[0][24])) in first
    assert (silent, oa.q23_word(model.leaked[0][25])) in first
    model.key_off(36, 1000)
    model.mode = oa.CLEAN
    assert (sounding, 0) in model.leak(0)
