#!/usr/bin/env python3
"""Compare the B3 key model (`organ_b3_alloc`) with the ARM's note-on and note-off, write for write.

On the booted ARM harness with organ model 0, sends random MIDI keys and drawbar changes and checks
every PNO write and the 20 voice records. The model takes each key's wheels, tapers and drawbar
levels from the OS file and `b3-fw-keys.csv` (window positions), not from the ARM's RAM, so a pass
also checks those sources. The periodic tonewheel leakage `0xC00BD9E0` is patched to return at
once: it is not part of the key routines.

    uv run --with unicorn --with capstone python tools/arm_b3_alloc_oracle.py \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin KEYDOWN.snap \
        --drawbars 888888888 803006040 --percussion off second third --seeds 1 2
    ... --golden   # the fixed script of the Rust test: event ticks and the FNV of the writes
    ... --golden-change  # keys 48 60 64 held, drawbars to 868000004: FNV of the DSP words
    ... --golden-all  # every key down then up: FNV of the writes and of the 20 voice records

The addresses are OS v1.66. The snapshot path is a local cache of the booted harness (created
when missing, never committed). Research: `docs/research/organ-b3-voice-alloc.md`.
"""

from __future__ import annotations

import argparse
import csv
import random
import struct
import sys
from collections.abc import Sequence
from pathlib import Path

import arm_bass_alloc_oracle as bo
import organ_b3_alloc as ob3
import organ_bass_alloc as oa

KEY_DOWN = 0xC00BF890
DRAWBAR_CURVE = (0, 3, 6, 13, 22, 39, 62, 87, 127)  # `FIRMWARE_DRAWBAR_CURVE` of `drawbar.rs`
KEY_TAPER = 0x2809DC  # 128 keys x 9 footages of u32, low byte used (`b3_key_taper.rs`)
POSITIONS = Path(__file__).resolve().parent.parent / "docs/research/data/b3-fw-keys.csv"
KEYS = range(24, 109)
PERCUSSION = ("off", "second", "third")
GAPS = (10, 11, 20, 40, 60, 120, 300, 1500)
SETTLE = 3000  # ticks after a panel edit: its deferred rewrite must not fall into the run
CHANGE_GAP = 1500
WINDOW_END = (oa.WINDOW[0] + ob3.WORDS, oa.WINDOW[1] + ob3.WORDS)


def drawbar_keys(code: bytes, positions: str) -> dict[int, list[oa.Partial]]:
    """The nine drawbar partials of every key: wheel from the captured window position, taper
    from the OS table."""
    rows = {
        (int(r["key"]), int(r["footage"])): int(r["index"])
        for r in csv.DictReader(positions.splitlines())
        if r["window"] == "1"
    }
    return {
        key: [
            oa.Partial(0, f, rows[key, f] + ob3.FIRST_WHEEL, code[KEY_TAPER + 4 * (9 * key + f)])
            for f in range(9)
        ]
        for key in KEYS
    }


def levels(registration: str, percussion: str) -> list[list[int]]:
    """Level arrays of both items: the drawbar curve and the chosen harmonic."""
    drawbars = [DRAWBAR_CURVE[int(v)] for v in registration]
    return [drawbars, [0, 127] if percussion == "third" else [127, 0]]


def model_for(code: bytes, registration: str, percussion: str) -> ob3.B3:
    model = ob3.B3(
        oa.Tables.read(code),
        drawbar_keys(code, POSITIONS.read_text()),
        levels(registration, percussion),
    )
    model.b3 = ob3.B3Tables.read(code)
    model.percussion = percussion != "off"
    return model


def events(seed: int, length: int, span: tuple[int, int]) -> list[tuple[bool, int, int, int]]:
    """`(down, key, velocity, gap)`: the Bass oracle's key script with velocities and long gaps."""
    rng = random.Random(seed ^ 0x5EED)
    return [
        (down, key, rng.randint(1, 127) if down else rng.choice((0, 64, 127)), rng.choice(GAPS))
        for down, key, _gap in bo.script(seed, length, span)
    ]


def apply_writes(state: dict[int, int], writes: Sequence[tuple[int, int]]) -> None:
    """Keeps the window and gain words of `writes`: what the processor reads afterwards."""
    for at, word in writes:
        if at in oa.G_WORD or any(
            start <= at < end for start, end in zip(oa.WINDOW, WINDOW_END, strict=True)
        ):
            state[at] = word


def state_after(writes: Sequence[tuple[int, int]], before: dict[int, int]) -> dict[int, int]:
    state = dict(before)
    apply_writes(state, writes)
    return {at: word for at, word in state.items() if word}


class Arm:  # pragma: no cover - needs the firmware
    """Organ model 0 on the booted harness, held keys kept between events."""

    def __init__(self, code: Path, sram: Path, cache: Path) -> None:
        import arm_bass_real_path as rp

        self.h = rp.Harness(code, sram, cache, 0, 60)
        self.emu = self.h.emu

    def prepare(self, registration: str, percussion: str) -> None:
        import arm_edit_capture as aec
        from arm_organ_perc import PERC_IDS

        self.h.restore()
        self.h.set_drawbars(0, registration)
        if percussion != "off":
            stores = aec.first_store_per_layer(aec.find_stores(self.emu))
            store = next(s for s in stores if s.kind == "organ").address
            for name, value in (("enable", 1), ("harmonic", int(percussion == "third"))):
                aec.apply_value(self.emu, store, PERC_IDS[name], value, window=400_000)
        setup = self.h.setup
        setup.freeze()
        setup.reset()
        setup.rig.tick(SETTLE)
        self.emu.uc.mem_write(bo.LEAKAGE, struct.pack("<I", bo.BX_LR))
        self.emu.uc.ctl_remove_cache(bo.LEAKAGE, bo.LEAKAGE + 0x250)

    def word(self, address: int) -> int:
        return self.emu.read32(address)

    def voices(self) -> list[tuple]:
        """The 20 voice records in the form of `bass_oracle.model_state`."""
        array = self.word(self.word(bo.POOL_WORD))
        out = []
        for i in range(20):
            v = self.word(array + 4 * i)
            alloc, start, end = (self.word(v + o) for o in (8, 0x10, 0x18))
            if alloc == 0 and start == 0:
                out.append((None, 0, 0, 0, False, False))
                continue
            entry = self.word(v + 0x38)
            item = 1 if self.word(v + 0x28) == 1 else 0
            owner = ob3.TRIGGER if entry == 0xFFFFFFFF else (item, self.word(v + 0x34), entry)
            live = self.emu.uc.mem_read(v + 0x30, 1)[0] != 0
            out.append((owner, alloc, start, end, self.word(v + 4) == 1, live))
        return out

    def send(self, down: bool, key: int, velocity: int, gap: int) -> list[tuple[int, int]]:
        import arm_keydown as kd

        rig = self.h.setup.rig
        rig.send(kd.note_on(key, velocity) if down else kd.note_off(key, velocity=velocity))
        out: list[tuple[int, int]] = []
        for _ in range(gap):
            out += [
                (m.dm_word, m.word2)
                for _t, m in rig.tick(1)
                if m.chip == "PNO" and m.dm_word not in bo.IDLE_WORDS
            ]
        return out

    def change_drawbars(self, registration: str) -> list[tuple[int, int]]:
        self.emu.clear_messages()
        self.h.set_drawbars(0, registration)
        out = [(m.dm_word, m.word2) for m in self.emu.messages if m.chip == "PNO"]
        rig = self.h.setup.rig
        for _ in range(CHANGE_GAP):
            out += [(m.dm_word, m.word2) for _t, m in rig.tick(1) if m.chip == "PNO"]
        return out


def run(arm: Arm, model: ob3.B3, script) -> tuple[list[int], list, dict[int, int]]:  # noqa: ANN001  # pragma: no cover
    """Replays `script` on ARM and model. Returns ARM ticks, writes and window state; raises on
    a difference."""
    ticks, stream, dsp = [], [], {}
    for step, (down, key, velocity, gap) in enumerate(script):
        guess, before = arm.word(bo.TICK_WORD), arm.voices()
        got = arm.send(down, key, velocity, gap)
        after = arm.voices()
        tick = bo.event_tick(before, after, guess, model, down, key)
        want = (model.key_on if down else model.key_off)(key, tick)
        state = bo.model_state(model)
        if want != got or state != after:
            first = next((i for i, (g, w) in enumerate(zip(got, want)) if g != w), None)
            voices = [i for i, (a, b) in enumerate(zip(after, state)) if a != b]
            raise SystemExit(
                f"difference at event {step} ({'on' if down else 'off'} {key}): "
                f"{len(got)} ARM writes, {len(want)} model writes, first differing {first}, "
                f"voices {voices}"
            )
        apply_writes(dsp, got)
        ticks.append(tick)
        stream += got
    return ticks, stream, dsp


def check_change(arm: Arm, model: ob3.B3, registration: str, percussion: str, dsp) -> int:  # noqa: ANN001  # pragma: no cover
    """A drawbar change under the held keys: the windows and gains the processor ends up with."""
    got = arm.change_drawbars(registration)
    want = model.set_levels(levels(registration, percussion))
    ours, theirs = state_after(want, dsp), state_after(got, dsp)
    if ours != theirs:
        diff = sorted(at for at in set(ours) | set(theirs) if ours.get(at) != theirs.get(at))
        raise SystemExit(
            f"drawbar change to {registration}: {len(diff)} words differ, "
            f"first {[hex(a) for a in diff[:4]]}"
        )
    return len(theirs)


# The script of the Rust golden: `(down, key, ticks of the harness to run after it)`.
SCRIPT: tuple[tuple[bool, int, int], ...] = (
    (True, 48, 40),
    (True, 60, 20),
    (True, 64, 10),
    (False, 48, 11),
    (True, 48, 120),
    (True, 72, 10),
    (False, 60, 40),
    (False, 72, 10),
    (True, 72, 300),
    (False, 64, 20),
    (False, 48, 20),
    (False, 72, 1500),
    (True, 24, 40),
    (True, 108, 40),
    (False, 24, 120),
    (False, 108, 120),
)


# `(down, key, ticks to run after it)` of the all-keys golden: the soft clip, the top percussion
# wheels, the contact delays and the voice stealing.
ALL_KEYS: tuple[tuple[bool, int, int], ...] = tuple((True, k, 30) for k in KEYS) + tuple(
    (False, k, 30) for k in KEYS
)


def voice_bytes(voices: Sequence[tuple], base: int) -> bytes:
    """The 20 voice records as the Rust golden hashes them, times relative to `base`."""
    out = b""
    for owner, alloc, start, end, releasing, live in voices:
        if owner is None:
            out += bytes([254] * 3) + struct.pack("<qqq", 0, 0, 0)
        else:
            who = bytes([255] * 3) if owner == ob3.TRIGGER else bytes(owner)
            out += who + struct.pack("<qqq", alloc - base, start - base, end - base)
        out += bytes([int(releasing), int(live)])
    return out


def run_all(arm: Arm, model: ob3.B3) -> tuple[int, int, int]:  # pragma: no cover
    """Plays `ALL_KEYS` on both; returns the write count and the two hashes of the ARM."""
    stream, records, base = [], b"", None
    for down, key, gap in ALL_KEYS:
        ticks, got, _ = run(arm, model, [(down, key, 100, gap)])
        base = ticks[0] if base is None else base
        stream += got
        records += voice_bytes(arm.voices(), base)
        ALL_TICKS.append(ticks[0] - base)
    return len(stream), bo.stream_hash(stream), bo.fnv1a(records)


ALL_TICKS: list[int] = []


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    p.add_argument("code", type=Path)
    p.add_argument("sram", type=Path)
    p.add_argument("cache", type=Path)
    p.add_argument("--drawbars", nargs="+", default=["888888888"])
    p.add_argument("--percussion", nargs="+", choices=PERCUSSION, default=list(PERCUSSION))
    p.add_argument("--seeds", type=int, nargs="+", default=[1])
    p.add_argument("--length", type=int, default=100)
    p.add_argument("--golden", action="store_true")
    p.add_argument("--golden-change", action="store_true")
    p.add_argument("--golden-all", action="store_true")
    return p.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:  # pragma: no cover - needs the firmware
    a = parse_args(argv)
    code = a.code.read_bytes()
    arm = Arm(a.code, a.sram, a.cache)
    for registration in a.drawbars:
        for percussion in a.percussion:
            name = f"drawbars {registration}, percussion {percussion}"
            if a.golden_all:
                arm.prepare(registration, percussion)
                model = model_for(code, registration, percussion)
                ALL_TICKS.clear()
                count, writes, records = run_all(arm, model)
                steps = sorted({b - a for a, b in zip(ALL_TICKS, ALL_TICKS[1:])})
                print(f"{name}: {count} writes, FNV {writes:#018x}, voices {records:#018x}")
                print(f"  gaps between events: {steps}")
                continue
            if a.golden_change:
                arm.prepare(registration, percussion)
                model = model_for(code, registration, percussion)
                script = [(True, key, 100, 300) for key in (48, 60, 64)]
                _, _, dsp = run(arm, model, script)
                got = arm.change_drawbars("868000004")
                words = sorted(state_after(got, dsp).items())
                print(f"{name}: {len(words)} words, FNV {bo.stream_hash(words):#018x}")
                continue
            if a.golden:
                arm.prepare(registration, percussion)
                model = model_for(code, registration, percussion)
                script = [(down, key, 100, gap) for down, key, gap in SCRIPT]
                ticks, stream, _ = run(arm, model, script)
                base = ticks[0]
                print(f"{name}: ticks {[t - base for t in ticks]}")
                print(f"  {len(stream)} writes, FNV {bo.stream_hash(stream):#018x}")
                continue
            for seed in a.seeds:
                arm.prepare(registration, percussion)
                model = model_for(code, registration, percussion)
                _, stream, dsp = run(arm, model, events(seed, a.length, (36, 96)))
                words = check_change(arm, model, "868000004", percussion, dsp) if model.held else 0
                print(
                    f"{name}, seed {seed}: {a.length} events, {len(stream)} writes and the 20 "
                    f"voice records equal; drawbar change under {len(model.held)} held keys: "
                    f"{words} window and gain words equal",
                    flush=True,
                )
    return 0


if __name__ == "__main__":
    sys.exit(main())
