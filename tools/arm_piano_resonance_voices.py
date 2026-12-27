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
    by_partial: dict[int, list[tuple[int, int]]] = {}
    for k in keys:
        if k - strike in intervals:
            partial, weight = intervals[k - strike]
            by_partial.setdefault(partial, []).append((weight, k))
    for partial, terms in by_partial.items():
        key = strike + partials[partial]
        if key < first_undamped:
            out.append((key, struck_gain(terms, level_db)))
    return sorted(out)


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

    def answer(*_) -> None:  # noqa: ANN002
        emu.write32(emu.read32(emu.reg(13)), ns.level_word)
        emu.set_reg(15, READ_RETURN)

    def on_request(*_) -> None:  # noqa: ANN002
        fields = (REQUEST_KEY, REQUEST_POSITION, REQUEST_PARTIAL)
        request[:] = [emu.read32(emu.reg(0) + at) for at in fields]

    def on_gain(*_) -> None:  # noqa: ANN002
        # r2 is the rise time in ms: 0 for the note's own voices, set for the job's.
        if emu.reg(2):
            key, position, partial = request
            voices.append((key + partial, position, emu.reg(1)))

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
        rig.send(kd.note_on(strike, 100))
        rig.tick(400)
        got = sorted((key, gain / UNITY) for key, _, gain in voices)
        # 416 is the internal velocity of MIDI velocity 100 (`piano/timbre_gain.rs`).
        want = expected(held, strike, intervals, partials, first_undamped, level_db, 416)
        # Position 93 is `struck_position(27)`, the strike's position at velocity 100.
        positions = {position for _, position, _ in voices}
        ok = compare(want, got) and positions <= {struck_position(27), HELD_POSITION}
        failed += not ok
        verdict = "ok" if ok else "DIFFERS"
        print(f"held {held} strike {strike}: {verdict}, (key, position, gain) {voices}")
    print(f"{len(SCENARIOS) - failed}/{len(SCENARIOS)} scenarios ok")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
