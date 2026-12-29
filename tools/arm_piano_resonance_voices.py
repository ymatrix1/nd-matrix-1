#!/usr/bin/env python3
"""The String Res resonance voices of the ARM against the law the engine ports.

Runs the OS in the emulator, holds keys, strikes one more and reads every voice the job
`0xC00AE174` requests: key, stroke position and gain word. Each is compared with the law of
`crates/nord-core/src/piano/resonance_voices` (`docs/research/piano-resonance-voices.md`). The
DSP level read `0xC00B6BB0` gets a quiet word (the emulator does not answer it).

    python tools/arm_piano_resonance_voices.py <CODE> <SRAM> --cache target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"

Reads the local firmware only; prints derived numbers (never commit the firmware).
"""

from __future__ import annotations

import argparse
import math
import struct
import sys
from pathlib import Path

READ_CALL, READ_RETURN, QUEUE_TAKE = 0xC00B6BB0, 0xC00B6BB4, 0xC00B6B68
REQUEST, SET_GAIN = 0xC00A8D98, 0xC00B5C98
# Words of the voice request: key of the note, stroke position, semitones of the partial.
REQUEST_KEY, REQUEST_POSITION, REQUEST_PARTIAL = 0x0C, 0x24, 0x90
STRING_RES_FLAGS = (0x2C7, 0x352)
QUIET_WORD = 0x009C009C
# `bank0_CODE` offsets of OS v1.66 (the tables are read, never written out).
INTERVALS_AT, INTERVALS, PARTIALS_AT, PARTIALS = 0x2A7438, 31, 0x2A75AC, 11
# File bytes of the `.npno` header: first undamped key, level of the struck key's voices (dB).
FIRST_UNDAMPED, LEVEL_DB = 0x439, 0x5CD
UNITY = 1 << 23
HELD_POSITION = 210
HELD_VOICE_KEY = 64


def struck_position(position: int) -> int:
    """Stroke position of the struck key's voices for the strike's position `T`."""
    return position - position // 3 + 75


def held_gain(internal_velocity: int) -> float:
    """Gain of a held key's voice: `0.25 (v / 127)^2`, `v` the internal velocity over 8."""
    return 0.25 * ((internal_velocity >> 3) / 127) ** 2


def struck_gain(terms: list[tuple[int, int]], level_db: int) -> float:
    """Gain of the voice of one partial from its `(Q23 weight, held key)` terms."""
    total = sum(w / UNITY * 10 ** ((key - 60) / 80) for w, key in terms)
    return 3 / 16 * 10 ** (level_db / 20) * total / math.sqrt(len(terms))


def expected(
    held: list[int],
    strike: int,
    intervals: dict[int, tuple[int, int]],
    partials: list[int],
    first_undamped: int,
    level_db: int,
    internal_velocity: int,
) -> list[tuple[int, float]]:
    """`(key, gain)` of every voice the law gives, sorted."""
    keys = [k for k in held if k != strike and k < first_undamped]
    # A held key has a voice of its own below the struck key or below key 64.
    out = [(k, held_gain(internal_velocity)) for k in keys if k < max(strike, HELD_VOICE_KEY)]
    gains = partial_gains(keys, strike, intervals, partials, first_undamped, level_db)
    return sorted(out + list(gains.items()))


def partial_gains(
    keys: list[int],
    strike: int,
    intervals: dict[int, tuple[int, int]],
    partials: list[int],
    first_undamped: int,
    level_db: int,
) -> dict[int, float]:
    """`key: gain` of the struck key's voices for the held `keys`."""
    by_partial: dict[int, list[tuple[int, int]]] = {}
    for k in keys:
        if k - strike in intervals:
            partial, weight = intervals[k - strike]
            by_partial.setdefault(partial, []).append((weight, k))
    return {
        strike + partials[partial]: struck_gain(terms, level_db)
        for partial, terms in by_partial.items()
        if strike + partials[partial] < first_undamped
    }


def release_writes(before: dict[int, float], after: dict[int, float]) -> dict[int, float]:
    """The voices a release moves: `key: new gain`, zero for a voice with no held key left."""
    return {
        key: after.get(key, 0.0)
        for key, gain in before.items()
        if not math.isclose(after.get(key, 0.0), gain, rel_tol=1e-3)
    }


def tables(code: bytes) -> tuple[dict[int, tuple[int, int]], list[int]]:
    """The interval map `held - struck -> (partial, weight)` and the partials' semitones."""
    rows = (struct.unpack_from("<iiI", code, INTERVALS_AT + 12 * i) for i in range(INTERVALS))
    intervals = {interval: (partial, weight) for interval, partial, weight in rows}
    partials = [struct.unpack_from("<i", code, PARTIALS_AT + 16 * i)[0] for i in range(PARTIALS)]
    return intervals, partials


def compare(want: list[tuple[int, float]], got: list[tuple[int, float]]) -> bool:
    """Same keys, gains within 0.1 % (the ARM truncates its fixed point words)."""
    return [k for k, _ in want] == [k for k, _ in got] and all(
        abs(a - b) <= 1e-3 * a for (_, a), (_, b) in zip(want, got, strict=True)
    )


SCENARIOS = [
    ([48], 60),
    ([48], 67),
    ([48], 36),
    ([48], 49),
    ([48], 51),
    ([48, 55], 72),
    ([48, 36, 41], 60),
    ([60, 67], 48),
    ([24], 36),
    ([87], 75),
    ([90], 78),
    ([84], 96),
    ([63], 62),
    ([64], 63),
    ([67], 68),
    ([75], 63),
]


# (keys held, key struck, order in which the held keys are then let go).
RELEASE_SCENARIOS = [
    ([48], 72, [48]),
    ([48, 36], 72, [36, 48]),
    ([48, 36], 60, [48, 36]),
    ([48, 36], 60, [36, 48]),
    ([48, 36, 24], 72, [24, 36, 48]),
    ([67], 55, [67]),
    ([48], 72, [72, 48]),
    ([48, 36], 60, [60, 36]),
]
# (pedal controller, keys held, key struck, keys let go under the pedal before it is lifted).
# CC64 is the damper, CC66 the sostenuto, pressed after the strike.
PEDAL_SCENARIOS = [
    (64, [48, 36], 60, [48]),
    (64, [48], 72, [48, 72]),
    (66, [48, 36], 60, [48]),
    (66, [48], 72, [72, 48]),
]
# The ramp time of every gain the ARM writes at a release.
RELEASE_MS = 100


# (keys held before the pedal, notes under it as `(key, down)`, ms waited before the lift).
LIFT_SCENARIOS = [
    ([48], [(72, True)], 400),
    ([], [(48, True), (72, True), (48, False)], 400),
    ([48], [(72, True), (72, False)], 1000),
    ([48], [(72, True), (67, True)], 400),
    ([], [(48, True), (60, True), (67, True)], 4000),
    ([48], [(48, False), (72, True)], 400),
    ([48], [(72, True), (48, False), (48, True)], 400),
    ([48], [(72, True), (67, True), (72, False), (72, True)], 400),
]
# The request word holding the ms a queued strike waited, and the two instructions around the
# decay of the stroke level (`r4 + 0x38`, rate word at `+0x3C`).
REQUEST_WAITED, DECAY_IN, DECAY_OUT = 0x88, 0xC00A9C48, 0xC00A9CC8
# Return address of the gain write that builds a voice of the struck key.
BUILD_RETURN = 0xC00AEE74
# Return addresses of the two gain writes of a normal strike's own voices, and the larger of them:
# the gain every resonance gain word is relative to.
OWN_VOICE_RETURNS = (0xC00A9E24, 0xC00A9E40)
OWN_VOICE_GAIN = 0.25
# Decay steps per millisecond and what the rate word is divided by.
STEPS_PER_MS, RATE_UNITY = 1.8375, (1 << 23) + 256


def decayed(level: int, rate_word: int, ms: int) -> float:
    """The stroke level of a strike that waited `ms` for the pedal lift."""
    return level * (rate_word / RATE_UNITY) ** (ms * STEPS_PER_MS)


def lifted(events: list[tuple[int, bool]], held: list[int]) -> list[tuple[int, list, list]]:
    """`(struck key, keys held at the strike, those of them kept until the lift)`, one entry per
    key struck under the pedal, in order of their latest strike. A key let go after the strike
    is not kept, even when it is pressed again."""
    down, strikes = list(held), []
    for key, on in events:
        if on:
            strikes = [s for s in strikes if s[0] != key] + [(key, list(down), list(down))]
            down.append(key)
        else:
            down.remove(key)
            for *_, kept in strikes:
                if key in kept:
                    kept.remove(key)
    return strikes


def level_word(text: str) -> int:
    """A 32-bit word written in hex or decimal."""
    value = int(text, 0)
    if not 0 <= value <= 0xFFFF_FFFF:
        raise argparse.ArgumentTypeError(f"{text} is not a 32-bit word")
    return value


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument(
        "--level-word",
        type=level_word,
        default=QUIET_WORD,
        help="the word every DSP level read returns (default quiet; 0 reads as loud)",
    )
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    intervals, partials = tables(ns.image.read_bytes())
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    level_db = struct.unpack_from("<b", npno, LEVEL_DB)[0]
    first_undamped = npno[FIRST_UNDAMPED]
    voices: list[tuple[int, int, int]] = []
    request = [0, 0, 0]
    # Every ramped gain write, as `(voice slot, gain, ms)`, and the key of each partial voice.
    writes: list[tuple[int, int, int]] = []
    slots: dict[int, int] = {}

    def answer(*_) -> None:  # noqa: ANN002
        emu.write32(emu.read32(emu.reg(13)), ns.level_word)
        emu.set_reg(15, READ_RETURN)

    def on_request(*_) -> None:  # noqa: ANN002
        fields = (REQUEST_KEY, REQUEST_POSITION, REQUEST_PARTIAL)
        request[:] = [emu.read32(emu.reg(0) + at) for at in fields]

    own: list[float] = []

    def on_gain(*_) -> None:  # noqa: ANN002
        if emu.reg(14) in OWN_VOICE_RETURNS:
            own.append(emu.reg(1) / UNITY)
        # r2 is the rise time in ms: 0 for the note's own voices, set for the job's.
        if emu.reg(2):
            key, position, partial = request
            voices.append((key + partial, position, emu.reg(1)))
            slot = emu.read32(emu.reg(0))
            writes.append((slot, emu.reg(1), emu.reg(2)))
            if position != HELD_POSITION:
                slots[slot] = key + partial

    emu.uc.hook_add(UC_HOOK_CODE, answer, begin=READ_CALL, end=READ_CALL)
    emu.skip_instruction(QUEUE_TAKE)
    emu.uc.hook_add(UC_HOOK_CODE, on_request, begin=REQUEST, end=REQUEST)
    emu.uc.hook_add(UC_HOOK_CODE, on_gain, begin=SET_GAIN, end=SET_GAIN)
    rig.tick(2)
    blob = ast.snapshot(emu)
    failed = 0
    for held, strike in SCENARIOS:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, b"\x01")
        for note in held:
            rig.send(kd.note_on(note, 90))
            rig.tick(150)
        voices.clear()
        own.clear()
        rig.send(kd.note_on(strike, 100))
        rig.tick(400)
        got = sorted((key, gain / UNITY) for key, _, gain in voices)
        # 416 is the internal velocity of MIDI velocity 100 (`piano/timbre_gain.rs`).
        want = expected(held, strike, intervals, partials, first_undamped, level_db, 416)
        # Position 93 is `struck_position(27)`, the strike's position at velocity 100.
        positions = {position for _, position, _ in voices}
        ok = compare(want, got) and positions <= {struck_position(27), HELD_POSITION}
        ok &= max(own, default=0.0) == OWN_VOICE_GAIN
        failed += not ok
        verdict = "ok" if ok else "DIFFERS"
        print(f"held {held} strike {strike}: {verdict}, (key, position, gain) {voices}")
    print(f"{len(SCENARIOS) - failed}/{len(SCENARIOS)} scenarios ok")
    release_failed = 0
    for held, strike, order in RELEASE_SCENARIOS:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, b"\x01")
        for note in held:
            rig.send(kd.note_on(note, 90))
            rig.tick(150)
        slots.clear()
        rig.send(kd.note_on(strike, 100))
        rig.tick(400)
        partial_slots = dict(slots)
        law = (strike, intervals, partials, first_undamped, level_db)
        down = list(held)
        ok = bool(partial_slots)
        for note in order:
            before = partial_gains(down, *law)
            down = [k for k in down if k != note]
            want_moves = release_writes(before, partial_gains(down, *law))
            writes.clear()
            rig.send(kd.note_off(note))
            rig.tick(400)
            moves = {partial_slots[s]: (g / UNITY, ms) for s, g, ms in writes if s in partial_slots}
            same = sorted(moves) == sorted(want_moves) and all(
                ms == RELEASE_MS and math.isclose(g, want_moves[k], rel_tol=1e-3)
                for k, (g, ms) in moves.items()
            )
            ok &= same
            verdict = "ok" if same else f"DIFFERS from {want_moves}"
            print(f"held {held} strike {strike} off {note}: {verdict}, {moves}")
        release_failed += not ok
    total = len(RELEASE_SCENARIOS)
    print(f"{total - release_failed}/{total} release scenarios ok")
    # Releases under the damper or sostenuto pedal: nothing moves until the pedal is lifted.
    pedal_failed = 0
    for controller, held, strike, order in PEDAL_SCENARIOS:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, b"\x01")
        for note in held:
            rig.send(kd.note_on(note, 90))
            rig.tick(150)
        slots.clear()
        rig.send(kd.note_on(strike, 100))
        rig.tick(400)
        partial_slots = dict(slots)
        rig.send(bytes([0xB0, controller, 127]))
        rig.tick(200)
        writes.clear()
        for note in order:
            rig.send(kd.note_off(note))
            rig.tick(200)
        early = [s for s, _, _ in writes if s in partial_slots]
        writes.clear()
        rig.send(bytes([0xB0, controller, 0]))
        rig.tick(600)
        law = (strike, intervals, partials, first_undamped, level_db)
        left = [k for k in held if k not in order]
        want_moves = release_writes(partial_gains(held, *law), partial_gains(left, *law))
        moves = {partial_slots[s]: (g / UNITY, ms) for s, g, ms in writes if s in partial_slots}
        ok = bool(partial_slots) and not early and sorted(moves) == sorted(want_moves)
        ok = ok and all(
            ms == RELEASE_MS and math.isclose(g, want_moves[k], rel_tol=1e-3)
            for k, (g, ms) in moves.items()
        )
        pedal_failed += not ok
        verdict = "ok" if ok else f"DIFFERS from {want_moves}"
        print(f"CC{controller} held {held} strike {strike} off {order}: {verdict}, {moves}")
    total = len(PEDAL_SCENARIOS)
    print(f"{total - pedal_failed}/{total} pedal release scenarios ok")
    # Strikes under the damper pedal, built at the lift.
    image = ns.image.read_bytes()
    lift_ms = {
        struct.unpack_from("<i", image, PARTIALS_AT + 16 * i)[0]: struct.unpack_from(
            "<I", image, PARTIALS_AT + 16 * i + 12
        )[0]
        for i in range(PARTIALS)
    }
    built: list[tuple[int, float, int, int]] = []
    final: dict[int, tuple[int, float]] = {}
    decays: list[tuple[int, int, int, int]] = []
    pending = [0, 0]

    def on_lifted_gain(*_) -> None:  # noqa: ANN002
        slot, gain, ms = emu.read32(emu.reg(0)), emu.reg(1) / UNITY, emu.reg(2)
        if emu.reg(14) == BUILD_RETURN:
            key, position, partial = request
            built.append((key + partial, gain, position, ms))
            final[slot] = (key + partial, gain)
        elif slot in final:
            final[slot] = (final[slot][0], gain)

    def on_decay_in(*_) -> None:  # noqa: ANN002
        r4 = emu.reg(4)
        pending[:] = [emu.read32(r4 + 0x38), emu.read32(r4 + 0x3C)]

    def on_decay_out(*_) -> None:  # noqa: ANN002
        if pending[0]:
            decays.append((*pending, emu.read32(emu.reg(4) + 0x38), waited[0]))
            pending[0] = 0

    waited = [0]

    def on_waited(*_) -> None:  # noqa: ANN002
        waited[0] = emu.read32(emu.reg(0) + REQUEST_WAITED)

    emu.uc.hook_add(UC_HOOK_CODE, on_lifted_gain, begin=SET_GAIN, end=SET_GAIN)
    emu.uc.hook_add(UC_HOOK_CODE, on_waited, begin=REQUEST, end=REQUEST)
    emu.uc.hook_add(UC_HOOK_CODE, on_decay_in, begin=DECAY_IN, end=DECAY_IN)
    emu.uc.hook_add(UC_HOOK_CODE, on_decay_out, begin=DECAY_OUT, end=DECAY_OUT)
    lift_failed = 0
    for held, events, wait in LIFT_SCENARIOS:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, b"\x01")
        for note in held:
            rig.send(kd.note_on(note, 90))
            rig.tick(150)
        rig.send(bytes([0xB0, 64, 127]))
        rig.tick(100)
        built.clear()
        for key, on in events:
            rig.send(kd.note_on(key, 100) if on else kd.note_off(key))
            rig.tick(150)
        early = list(built)
        rig.tick(wait)
        built.clear()
        final.clear()
        decays.clear()
        rig.send(bytes([0xB0, 64, 0]))
        rig.tick(600)
        want: list[tuple[int, float]] = []
        left: list[tuple[int, float]] = []
        times: list[int] = []
        groups: list[list[int]] = []
        for strike, at_strike, kept in lifted(events, held):
            others = [k for k in at_strike if k != strike and k < first_undamped]
            law = (strike, intervals, partials, first_undamped, level_db)
            gains = partial_gains(others, *law)
            after = partial_gains([k for k in others if k in kept], *law)
            groups.append(sorted(gains))
            want += gains.items()
            left += [(key, after.get(key, 0.0)) for key in gains]
            times += [lift_ms[key - strike] for key in gains]
        got = [(key, gain) for key, gain, _, _ in built]
        ok = not early and compare(sorted(want), sorted(got))
        # The jobs run in the order of the latest strikes.
        keys = iter(key for key, _ in got)
        ok &= [sorted(next(keys, -1) for _ in group) for group in groups] == groups
        ok &= compare(sorted(left), sorted(final.values()))
        ok &= [ms for *_, ms in built] == times
        ok &= all(position != HELD_POSITION for _, _, position, _ in built)
        ok &= bool(decays) == bool(got)
        ok &= all(abs(decayed(a, rate, ms) - b) <= 2 for a, rate, b, ms in decays)
        lift_failed += not ok
        verdict = "ok" if ok else "DIFFERS"
        print(f"held {held} under pedal {events}: {verdict}, {got} left {sorted(final.values())}")
    print(f"{len(LIFT_SCENARIOS) - lift_failed}/{len(LIFT_SCENARIOS)} pedal lift scenarios ok")
    return 1 if failed or release_failed or pedal_failed or lift_failed else 0


if __name__ == "__main__":
    sys.exit(main())
