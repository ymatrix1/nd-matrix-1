#!/usr/bin/env python3
"""What the PRU0 program does to a delay time change on the synth and piano FX units.

The ARM writes, per unit, a 12 byte record in PRU0 data RAM (`lenA lenB step:u16 flags:u8`,
`docs/research/fx-delay-pru.md`). `extract` boots the ARM image and saves the program the firmware
loads into PRU0 instruction RAM (under `target/`, never committed). `check` runs it in
`tools/pru_emu.py`:

* fade (flags without bit 6): the weight handed to the DSP after `n` iterations is
  `min(step n, 32768)`, from 0 while the step is 0;
* glide (flags bit 6): the read position approaches `lenA` by a factor `step / 8192` per
  iteration.

`record` drives the ARM delay time method `0xC01FF70C` and checks what it writes into the records
(the step words, the old time in `lenB`, the unit numbering): `check` writes those words itself, so
it cannot show that the ARM does.

    uv run --with unicorn python tools/pru_delay.py record bank0_CODE.bin bank0_SRAM.bin
    uv run --with unicorn python tools/pru_delay.py extract bank0_CODE.bin bank0_SRAM.bin
    python tools/pru_delay.py check target/pru0.bin

Only derived numbers are printed (D20, D128).
"""

from __future__ import annotations

import argparse
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pru_emu import Pru  # noqa: E402

#: VERIFIED: the PRU instruction RAM of PRU0 in the ARM map (AM1808)
IRAM = 0x01C38000
#: where the harness puts the constant tables and the two external memories (synthetic)
DRAM, SDRAM, DSP, INTC = 0, 0x8000_0000, 0x9000_0000, 0xA000_0000
#: the loop head the program jumps back to once per iteration (`jmp` over the event wait)
LOOP = 108
FULL = 0x8000
STEP_FADE, STEP_GLIDE = 15, 8190
GLIDE_FLAG, PAIR_FLAG = 0x40, 0x80
#: VERIFIED (run, boot of v1.66): the unit index of the piano records in the program's table
PIANO, SYNTH = 3, 0


def extract(code: Path, sram: Path) -> bytes:  # pragma: no cover - needs the firmware
    """Boots the ARM and returns the words it writes into PRU0 instruction RAM."""
    import arm_boot_full as bf
    import arm_steady as ast
    from unicorn import UC_HOOK_MEM_WRITE

    emu = bf.prepare(code, sram)
    seen: dict[int, int] = {}

    def hook(_uc, _access, address, size, value, _user) -> None:  # noqa: ANN001
        for i in range(size):
            seen[address - IRAM + i] = (value >> (8 * i)) & 0xFF

    emu.uc.hook_add(UC_HOOK_MEM_WRITE, hook, begin=IRAM, end=IRAM + 0x1FFF)
    ast.boot_to_main_loop(emu)
    if not seen:
        raise SystemExit("the boot wrote no PRU0 program")
    return bytes(seen.get(i, 0) for i in range(max(seen) + 1))


def machine(program: bytes) -> Pru:
    """The program past its own initialisation, waiting at the loop head."""
    pru = Pru(program, {0: INTC, 3: DRAM})
    pru.poke(DRAM, struct.pack("<II", SDRAM, DSP))
    pru.poke(INTC + 0x900, struct.pack("<I", 7))  # the event the loop waits for
    pru.events = 1 << 30
    pru.run_to(LOOP)
    return pru


def set_record(pru: Pru, unit: int, len_a: int, len_b: int, step: int, flags: int) -> None:
    pru.poke(DRAM + 8 + 12 * unit, struct.pack("<IIHBB", len_a, len_b, step, flags, 0))


def iterate(pru: Pru) -> None:
    pru.stores.clear()
    pru.loads.clear()
    pru.run_to(LOOP)


def weights(pru: Pru) -> list[int]:
    """The 16 bit weight words the last iteration stored to the DSP, in unit order."""
    return [struct.unpack("<H", d)[0] for a, d in pru.stores if a >= DSP and len(d) == 2]


def position(pru: Pru, unit: int) -> int:
    """The unit's word at `0x80`: the fade weight, or the gliding position in 20.12 samples."""
    return struct.unpack("<I", pru.peek(DRAM + 0x80 + 4 * unit, 4))[0]


def flags_of(unit: int) -> int:
    return unit * 2 | PAIR_FLAG if unit == SYNTH else 6


def tap_distances(program: bytes, unit: int, len_a: int, len_b: int) -> tuple[int, int]:
    """Bytes behind the write position of the two loads of a unit, A then B."""
    pru = machine(program)
    for u in range(10):
        set_record(pru, u, 0, 0, 0, 6)
    set_record(pru, unit, len_a, len_b, 0, flags_of(unit))
    write = pru.regs[14]
    iterate(pru)
    ring = [a - SDRAM for a, _ in pru.loads if SDRAM <= a < DSP]
    # two loads per unit, in unit order; each unit has its own 4 byte slot
    a, b = ring[2 * unit : 2 * unit + 2]
    slot = 4 * (flags_of(unit) & 0x3F)
    return tuple((write + slot - x) % (1 << 22) for x in (a, b))


def glide_factor(program: bytes, unit: int, iterations: int = 4096) -> float:
    """The factor left of a position error after `iterations` of the glide."""
    pru = machine(program)
    start, target = 30_000, 10_000
    pru.poke(DRAM + 0x80 + 4 * unit, struct.pack("<I", start << 12))
    set_record(pru, unit, target, 0, STEP_GLIDE, flags_of(unit) | GLIDE_FLAG)
    for _ in range(iterations):
        iterate(pru)
    return (position(pru, unit) - (target << 12)) / ((start - target) << 12)


def time_constant_s(factor: float, iterations: int, rate_hz: float) -> float:
    return -iterations / math.log(factor) / rate_hz


#: VERIFIED (`record`): entry of the ARM delay time method, OS v1.66
TIME_METHOD = 0xC01F_F70C
#: edit unit -> record index (`record` checks that no other record changes)
UNIT_RECORDS = {0: SYNTH, 4: PIANO}
FIELDS = (("lenA", 0, 4), ("lenB", 4, 4), ("step", 8, 2), ("flags", 10, 1))


def field_events(writes: list[tuple[int, int]], unit: int) -> list[tuple[str, int]]:
    """`(field, value)` in write order from `(data RAM offset, byte)` stores into the record."""
    base = 8 + 12 * unit
    events: list[tuple[str, int]] = []
    open_field: tuple[str, int] | None = None
    for offset, byte in writes:
        for name, start, width in FIELDS:
            at = offset - base - start
            if 0 <= at < width:
                if open_field != (name, at) or not events:
                    events.append((name, 0))
                events[-1] = (name, events[-1][1] | byte << (8 * at))
                open_field = (name, at + 1)
    return events


def digital_ok(events: list[tuple[str, int]], old: int) -> bool:
    """The fade handshake: `lenB` = old time, step 0, `lenA`, then step 15."""
    values = [(n, v) for n, v in events if n != "flags"]
    return (
        [n for n, _ in values] == ["lenB", "step", "lenA", "step"]
        and values[0][1] == old
        and values[1][1] == 0
        and values[3][1] == STEP_FADE
    )


def analog_ok(events: list[tuple[str, int]]) -> bool:
    """A change while gliding writes the new time only."""
    return [n for n, _ in events] == ["lenA"]


def limit_calls(rig, unit: int, emu) -> list[int]:  # noqa: ANN001  # pragma: no cover
    """Time method calls made by one new time edit with the tick held, at the caller's comparison,
    at each of [`LIMIT_CASES`]' distances from the last write. Every case starts from a reset unit:
    a refused write leaves a retry pending, and later edits do not reach the comparison."""
    from unicorn import UC_HOOK_CODE
    from unicorn.arm_const import UC_ARM_REG_R4

    out = []
    for ticks, _ in LIMIT_CASES:
        address, _ = rig.reset(unit, True)
        rig.set(address, "Edt_Effects_kDlyEnable", 1)
        rig.set(address, "Edt_Effects_kDlyClkEnable", 0)
        rig.set(address, "Edt_Effects_kDlyRateClkDiv", 8192, 6_000_000)
        seen: list[int] = []
        compared: list[int] = []

        def on_compare(uc, *_, after=ticks, hit=compared) -> None:  # noqa: ANN001
            obj = uc.reg_read(UC_ARM_REG_R4)
            last = int.from_bytes(bytes(uc.mem_read(obj + LAST_WRITE, 8)), "little")
            uc.mem_write(0x8000_1DC0, (last + after).to_bytes(8, "little"))
            hit.append(1)

        def on_time(*_, calls=seen) -> None:  # noqa: ANN001
            calls.append(1)

        hooks = [
            emu.uc.hook_add(UC_HOOK_CODE, on_compare, begin=LIMIT_COMPARE, end=LIMIT_COMPARE),
            emu.uc.hook_add(UC_HOOK_CODE, on_time, begin=TIME_METHOD, end=TIME_METHOD),
        ]
        rig.set(address, "Edt_Effects_kDlyRateClkDiv", 4000, 2_000_000)
        for h in hooks:
            emu.uc.hook_del(h)
        out.append(len(seen) if compared else -1)
    return out


def retry_lands(rig, unit: int, emu, change: int = 4800) -> int:  # noqa: ANN001  # pragma: no cover
    """A new time `change` ticks after the last write, then the timer stepped until the method is
    called: ticks after the last write of that call (to 20 ticks)."""
    from unicorn import UC_HOOK_CODE
    from unicorn.arm_const import UC_ARM_REG_R4

    address, _ = rig.reset(unit, True)
    rig.set(address, "Edt_Effects_kDlyEnable", 1)
    rig.set(address, "Edt_Effects_kDlyClkEnable", 0)
    rig.set(address, "Edt_Effects_kDlyRateClkDiv", 8192, 6_000_000)
    last: list[int] = []
    landed: list[int] = []

    def tick() -> int:
        return int.from_bytes(bytes(emu.uc.mem_read(0x8000_1DC0, 8)), "little")

    def on_compare(uc, *_) -> None:  # noqa: ANN001
        if not last:
            obj = uc.reg_read(UC_ARM_REG_R4)
            last.append(int.from_bytes(bytes(uc.mem_read(obj + LAST_WRITE, 8)), "little"))
            uc.mem_write(0x8000_1DC0, (last[0] + change).to_bytes(8, "little"))

    hooks = [
        emu.uc.hook_add(UC_HOOK_CODE, on_compare, begin=LIMIT_COMPARE, end=LIMIT_COMPARE),
        emu.uc.hook_add(
            UC_HOOK_CODE, lambda *_: landed.append(tick()), begin=TIME_METHOD, end=TIME_METHOD
        ),
    ]
    rig.set(address, "Edt_Effects_kDlyRateClkDiv", 4000, 2_000_000)
    # step the timer to just under the expected landing, then over it
    at = landing_tick(change) - 200
    for n in range(60):
        if landed:
            break
        emu.uc.mem_write(0x8000_1DC0, (last[0] + at + 20 * n).to_bytes(8, "little"))
        rig.set(address, "Edt_Effects_kDlyMix", 64 + n % 2, 300_000)
    for h in hooks:
        emu.uc.hook_del(h)
    return landed[0] - last[0] if landed else -1


def record(code: Path, sram: Path, cache: Path, params: Path) -> int:  # pragma: no cover
    """Harness run: the ARM's writes for three time changes per unit and mode."""
    import arm_edit_capture as cap
    import fx_enable as fe
    from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_WRITE
    from unicorn.arm_const import UC_ARM_REG_R0, UC_ARM_REG_R1

    rig = fe.Rig(code, sram, cache, params)
    emu = rig.emu
    data = 0x01C3_0000
    bad = 0

    def records() -> list[tuple[int, int, int, int]]:
        raw = bytes(emu.uc.mem_read(data + 8, 120))
        return [struct.unpack_from("<IIHB", raw, 12 * i) for i in range(10)]

    # the organ unit (3) has no PRU record, but its time goes through the same limited caller
    for unit in (*UNIT_RECORDS, ORGAN_UNIT):
        got = limit_calls(rig, unit, emu)
        print(f"unit {unit}: calls of a new edit {[t for t, _ in LIMIT_CASES]} ticks later: {got}")
        bad += got != [n for _, n in LIMIT_CASES]
        lands = retry_lands(rig, unit, emu)
        print(f"unit {unit}: a change 4800 ticks after a write is written at {lands} ticks")
        bad += not 0 <= lands - landing_tick(4800) <= 100
    for unit, index in UNIT_RECORDS.items():
        for mode in (0, 1):
            address, _ = rig.reset(unit, True)
            if mode:
                edit = rig.params["Edt_Effects_kDlyMode"].edit_id
                cap.apply_value(emu, address, edit, 1 << 16, 8_000_000)
            rig.set(address, "Edt_Effects_kDlyEnable", 1)
            rig.set(address, "Edt_Effects_kDlyClkEnable", 0)
            calls: list[tuple[int, int]] = []

            def on_time(uc, _a, _s, _u, seen=calls) -> None:  # noqa: ANN001
                seen.append((uc.reg_read(UC_ARM_REG_R0), uc.reg_read(UC_ARM_REG_R1)))

            hook = emu.uc.hook_add(UC_HOOK_CODE, on_time, begin=TIME_METHOD, end=TIME_METHOD)
            before = records()
            rig.set(address, "Edt_Effects_kDlyRateClkDiv", 8192, 6_000_000)
            emu.uc.hook_del(hook)
            obj, arg = calls[-1]
            others = [i for i, (a, b) in enumerate(zip(before, records())) if a != b]
            flags, step = records()[index][3], records()[index][2]
            ok = others in ([index], []) if mode else others == [index]
            if mode:
                ok &= bool(flags & GLIDE_FLAG) and step == STEP_GLIDE
            print(f"unit {unit} mode {mode}: record {index} step {step} flags {flags:#x}")
            for value in (arg // 2, arg // 3 * 2, arg // 3):
                old = records()[index][0]
                writes: list[tuple[int, int]] = []

                def on_write(_uc, _acc, at, size, v, _u, seen=writes) -> None:  # noqa: ANN001
                    seen.extend((at - data + i, (v >> (8 * i)) & 0xFF) for i in range(size))

                marks: list[tuple[int, int, int]] = []
                count = [0]

                def on_code(_uc, _a, _s, _u, n=count) -> None:  # noqa: ANN001
                    n[0] += 1

                def on_mark(_uc, _acc, at, size, v, _u, n=count, seen=marks) -> None:  # noqa: ANN001
                    for i in range(size):
                        offset = at - data + i - 8 - 12 * index
                        seen.append((n[0], offset, (v >> (8 * i)) & 0xFF))

                hooks = [
                    emu.uc.hook_add(UC_HOOK_CODE, on_code),
                    emu.uc.hook_add(UC_HOOK_MEM_WRITE, on_mark, begin=data, end=data + 0x7F),
                ]
                hook = emu.uc.hook_add(UC_HOOK_MEM_WRITE, on_write, begin=data, end=data + 0x7F)
                emu.call(TIME_METHOD, obj, value, max_insns=8_000_000)
                emu.uc.hook_del(hook)
                for h in hooks:
                    emu.uc.hook_del(h)
                if not mode:
                    gap = zero_window(marks)
                    print(f"  instructions with step = 0: {gap}")
                    ok &= gap > FRAME_CYCLES
                events = field_events(writes, index)
                stray = [o for o, _ in writes if not 0 <= o - 8 - 12 * index < 12]
                ok &= (analog_ok(events) if mode else digital_ok(events, old)) and not stray
                print(f"  change to {records()[index][0]} samples: {events}")
            bad += not ok
            print(f"  {'ok' if ok else 'FAIL'}")
    return int(bool(bad))


def zero_window(marks: list[tuple[int, int, int]]) -> int:
    """Instructions between the `step = 0` and the `step = 15` stores of one change, from
    `(instruction count, field offset, byte)` stores into the record (`step` is offset 8)."""
    at = [(n, byte) for n, offset, byte in marks if offset == 8]
    zero = next(n for n, byte in at if byte == 0)
    return next(n for n, byte in at if byte == STEP_FADE) - zero


def restart_weights(program: bytes, unit: int, seen_zero: bool) -> list[int]:
    """The weight 1 and 500 frames after a second change during a fade, with or without one
    iteration that reads `step = 0`."""
    pru = machine(program)
    set_record(pru, unit, 2000, 1000, 0, flags_of(unit))
    iterate(pru)
    set_record(pru, unit, 2000, 1000, STEP_FADE, flags_of(unit))
    for _ in range(1000):
        iterate(pru)
    if seen_zero:
        set_record(pru, unit, 3000, 2000, 0, flags_of(unit))
        iterate(pru)
    set_record(pru, unit, 3000, 2000, STEP_FADE, flags_of(unit))
    out = []
    for n in range(1, 501):
        iterate(pru)
        if n in (1, 500):
            out.append(weights(pru)[unit])
    return out


#: VERIFIED (`record`): ticks of the 24 kHz timer the ARM lets pass between two time writes
RATE_LIMIT_TICKS = 6000
#: one PRU pass is one DSP frame; in ARM cycles at 456 MHz
FRAME_CYCLES = int(456e6 / 43_402.344)
#: `(ticks after the last write, time method calls a new edit makes)`, both sides of the boundary
LIMIT_CASES = ((0, 0), (RATE_LIMIT_TICKS - 1, 0), (RATE_LIMIT_TICKS, 1))
#: VERIFIED (listing and `record`), OS v1.66: the caller reads the tick here to subtract the last
#: write time, with the delay object in `r4`; the time of that write is at `+0x50`
LIMIT_COMPARE, LAST_WRITE = 0xC002_4D80, 0x50
ORGAN_UNIT = 3


def landing_tick(change: int) -> int:
    """Ticks after the last write at which a change made `change` ticks after it is written: at
    once from the spacing on, else one spacing after the change, which arms the retry."""
    return change if change >= RATE_LIMIT_TICKS else change + RATE_LIMIT_TICKS


def fade_stores(program: bytes, unit: int, at: list[int]) -> dict[int, int]:
    """`{iteration: weight the DSP receives}` of a fade begun the way the ARM writes it."""
    pru = machine(program)
    set_record(pru, unit, 2000, 1000, 0, flags_of(unit))
    iterate(pru)
    set_record(pru, unit, 2000, 1000, STEP_FADE, flags_of(unit))
    out = {}
    for n in range(1, max(at) + 1):
        iterate(pru)
        if n in at:
            out[n] = weights(pru)[unit]
    return out


def tap_bytes(unit: int, length: int) -> int:
    """Bytes behind the write position of a tap `length` samples back: 64 a slot, two samples a
    slot on a synth unit."""
    return 64 * (length // 2 if flags_of(unit) & PAIR_FLAG else length)


def check(program: bytes) -> int:
    bad = 0
    marks = [1, 10, 1000, 2184, 2185, 3000]
    for name, unit in (("synth", SYNTH), ("piano", PIANO)):
        got = fade_stores(program, unit, marks)
        want = {n: min(STEP_FADE * n, FULL) for n in marks}
        bad += got != want
        print(f"{name} weight stored to the DSP after n iterations: {got}")
        a, b = tap_distances(program, unit, 2000, 1000)
        print(f"{name} taps behind the write position: A {a} bytes, B {b} bytes")
        bad += (a, b) != (tap_bytes(unit, 2000), tap_bytes(unit, 1000))
        again = restart_weights(program, unit, True)
        print(f"{name} second change mid-fade, weight 1 and 500 frames later: {again}")
        bad += again != [STEP_FADE, 500 * STEP_FADE]
        unseen = restart_weights(program, unit, False)
        print(f"{name} the same with step = 0 never read: {unseen}")
        bad += unseen != [STEP_FADE * 1001, STEP_FADE * 1500]  # no restart
        factor = glide_factor(program, unit)
        expected = (STEP_GLIDE / 8192) ** 4096
        tau = time_constant_s(factor, 4096, 43_402.344)
        print(
            f"{name} glide: error left after 4096 iterations {factor:.5f} "
            f"(pole 8190/8192: {expected:.5f}), time constant {1000 * tau:.1f} ms"
        )
        bad += abs(factor - expected) > 0.01
    return int(bool(bad))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    e = sub.add_parser("extract")
    e.add_argument("image", type=Path)
    e.add_argument("sram", type=Path)
    e.add_argument("--out", type=Path, default=Path("target/pru0.bin"))
    sub.add_parser("check").add_argument("program", type=Path)
    r = sub.add_parser("record")
    r.add_argument("image", type=Path)
    r.add_argument("sram", type=Path)
    r.add_argument("--cache", type=Path, default=Path("target/settled.snap"))
    r.add_argument("--params", type=Path, default=Path("docs/research/arm-edit-params.csv"))
    args = ap.parse_args(argv)
    if args.cmd == "extract":
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_bytes(extract(args.image, args.sram))
        print(f"wrote {args.out} ({args.out.stat().st_size} bytes)")
        return 0
    if args.cmd == "record":
        return record(args.image, args.sram, args.cache, args.params)
    return check(args.program.read_bytes())


if __name__ == "__main__":
    sys.exit(main())
