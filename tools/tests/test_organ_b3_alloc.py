"""Tests of the B3 key model (`organ_b3_alloc`), without the firmware."""

from __future__ import annotations

import struct

import organ_b3_alloc as ob3
import organ_bass_alloc as oa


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
    )


def b3(percussion: bool = False) -> ob3.B3:
    keys = {
        key: [oa.Partial(0, f, ob3.fold(key + 2 * f), 40 + f) for f in range(9)]
        for key in range(24, 109)
    }
    model = ob3.B3(tables(), keys, [[127] * 9, [127, 0]])
    model.b3 = ob3.B3Tables(
        order=[[(r + k) % 9 for k in range(9)] for r in range(17)],
        perc_shift=[-3] * 15,
        perc_base=[s << 19 for s in range(15)],
        perc_taper=[[100, 50] for _ in range(128)],
    )
    model.percussion = percussion
    return model


def addresses(writes: list[tuple[int, int]]) -> list[int]:
    return [a for a, _ in writes]


def test_percussion_wheels_fold_into_the_generator_range() -> None:
    assert [ob3.fold(w) for w in (0, 24, 67, 102, 103, 115)] == [24, 24, 67, 102, 91, 91]


def test_the_b3_tables_are_read_from_their_offsets() -> None:
    code = bytearray(0x2C0000)
    struct.pack_into("<I", code, ob3.ORDER + 36, 7)
    struct.pack_into("<i", code, ob3.PERC_SHIFT + 4, -3)
    struct.pack_into("<I", code, ob3.PERC_BASE + 8, 5)
    code[ob3.PERC_TAPER + 8 * 60 + 4] = 9
    t = ob3.B3Tables.read(bytes(code))
    assert (t.order[1][0], t.perc_shift[1], t.perc_base[2]) == (7, -3, 5)
    assert [p.taper for p in t.percussion_partials(60)] == [0, 9]
    assert t.soft_clip(ob3.PERC_CLIP) == ob3.PERC_CLIPPED
    assert t.soft_clip((1 << 21) + 8) == 1


def test_a_key_down_follows_the_order_row_of_its_call() -> None:
    model = b3()
    model.calls = 1
    writes = model.key_on(60, 1_000_000)
    generators = [a for a in addresses(writes) if oa.GEN_BASE <= a < oa.GEN_BASE + oa.WHEELS]
    assert generators[0] == oa.GEN_BASE + model.keys[60][1].wheel
    assert model.calls == 2
    assert sum(v.owner is not None for v in model.voices) == 9
    # a held key writes its gain only, an unknown one nothing; both count
    assert addresses(model.key_on(60, 1_000_001)) == [oa.G_WORD[0]]
    assert model.key_on(110, 1_000_002) == [] and model.calls == 4


def test_percussion_triggers_once_and_releases_the_gate_after_the_last_key() -> None:
    model = b3(percussion=True)
    first = model.key_on(60, 1_000_000)
    assert (ob3.GATE, 0) in first
    assert any(w == ob3.TRIGGER_BUS for _, w in first)
    assert ob3.TRIGGER in {v.owner for v in model.voices}
    second = model.key_on(64, 1_000_100)
    assert ob3.GATE not in addresses(second)
    assert not any(w == ob3.TRIGGER_BUS for _, w in second)
    assert ob3.GATE not in addresses(model.key_off(60, 2_000_000))
    assert model.key_off(64, 2_000_100)[-1] == (ob3.GATE, ob3.GATE_RELEASED)


def test_the_trigger_never_reuses_its_own_running_voice() -> None:
    model = b3()
    model.trigger(1_000)
    model.trigger(1_001)
    assert [v.owner for v in model.voices[:2]] == [ob3.TRIGGER, ob3.TRIGGER]


def test_a_level_change_rewrites_the_windows_under_held_keys() -> None:
    model = b3(percussion=True)
    assert model.set_levels([[64] * 9, [127, 0]]) == []
    model.key_on(60, 1_000_000)
    writes = model.set_levels([[127] * 9, [0, 127]])
    assert len(writes) == 2 * (ob3.WORDS + 1)
    third = ob3.fold(67) - ob3.FIRST_WHEEL
    assert dict(writes)[oa.WINDOW[1] + third] != 0
