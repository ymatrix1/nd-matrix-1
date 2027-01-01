#!/usr/bin/env python3
"""Which sounding String Res voices the ARM fast damps when a key is let go.

`arm_piano_resonance_voices.py` reads the job's ramped gain writes. This tool reads the sample
DSP's record writes (`arm_piano_keyup.events`) over the same release scenarios and prints, per
release, the records of resonance voices that get the allocator's fast damp (`F16`, about 2.2 ms):
the voice is cut by reuse, not by a rule of the job (`docs/research/piano-resonance-voices.md`
s13). The level read gets the quiet word, so the steal order here is not the instrument's.

    uv run --with unicorn python tools/arm_piano_resonance_damp.py <CODE> <SRAM> \
        --cache target/keydown.snap --ns4b "<backup>.ns4b" \
        --npno "Piano/Grand/White Grand XL 6.3.npno"

Reads the local firmware only; prints record numbers (never commit the firmware).
Provenance: EMPIRICAL (measurement script).
"""

from __future__ import annotations

import argparse
from collections.abc import Iterable
from pathlib import Path

import arm_piano_keyup as keyup
import arm_piano_resonance_voices as res

#: The decay word of the fast damp. VERIFIED (run, `docs/research/piano-resonance-voices.md`
#: s13): it is what the ARM writes to the records it is about to reuse.
FAST_DAMP_F16 = 0.9793313


def job_records(events: Iterable[keyup.Event]) -> set[int]:
    """Records the resonance job started at a strike: those started after the strike's own voices,
    which start first."""
    starts = [e for e in events if e.kind == "start"]
    first = min((e.tick for e in starts), default=0)
    return {e.record for e in starts if e.tick > first}


def damped(events: Iterable[keyup.Event], records: set[int]) -> list[int]:
    """Those of `records` that get the fast damp."""
    return sorted(
        {
            e.record
            for e in events
            if e.kind == "release" and abs(e.f16 - FAST_DAMP_F16) < 1e-5 and e.record in records
        }
    )


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ns = ap.parse_args(argv)
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    npno = pl.read_npno(ns.ns4b, ns.npno, limit=1 << 25)
    pl.LibraryStub({1: pl.device_image(npno, "Library.npno")}, pl.KIND_FULL).install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)

    def quiet(*_) -> None:  # noqa: ANN002
        emu.write32(emu.read32(emu.reg(13)), res.QUIET_WORD)
        emu.set_reg(15, res.READ_RETURN)

    emu.uc.hook_add(UC_HOOK_CODE, quiet, begin=res.READ_CALL, end=res.READ_CALL)
    emu.skip_instruction(res.QUEUE_TAKE)
    rig.tick(2)
    blob = ast.snapshot(emu)
    for held, strike, order in res.RELEASE_SCENARIOS:
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        ast.enable_real_timer(emu)
        for offset in res.STRING_RES_FLAGS:
            emu.uc.mem_write(pl.CORE0 + offset, b"\x01")

        def play(data: bytes, ticks: int) -> list[keyup.Event]:
            rig.send(data)
            return keyup.events(keyup.decode_writes(rig.tick(ticks)))

        for note in held:
            play(kd.note_on(note, 90), 150)
        records = job_records(play(kd.note_on(strike, 100), 400))
        for note in order:
            cut = damped(play(bytes([0x80, note, 0]), 400), records)
            records -= set(cut)
            print(
                f"held {held} strike {strike} off {note}: fast damped {cut}, left {sorted(records)}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
