#!/usr/bin/env python3
"""The firmware's arpeggiator step selector `0xC01DC280`: model, direct-call check, field capture.

Evidence: `docs/research/arp-step-law.md`. The selector turns the step index, the held key count
and the pattern object's mode fields into pool positions (one for Arp, a chord-sized window for
Poly). `model` restates it in Python (from the listing); `check` calls the ARM routine itself on a
grid of field values and compares; `fields` recalls a patched program, holds a chord and logs which
field values the program's own settings produce.

    C=target/fw_unpacked
    uv run --with unicorn python tools/arm_arp_select.py check $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --cache target/keydown.snap
    ARGS="$C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \
        --program SmoothLead.ns4p"
    uv run --with unicorn python tools/arm_arp_select.py fields $ARGS --set A.run=1 A.mode=1
    # KB Sync with Master Clock off: compare the step numbers around the release
    uv run --with unicorn python tools/arm_arp_select.py fields $ARGS --again 0.4 \
        --set A.run=1 A.pattern_on=0 A.mst_clk=0 A.kb_sync=0 A.rate=100
    # Gate mode: does RANGE (envelope hardness) reach the DSP?
    uv run --with unicorn python tools/arm_arp_select.py gate $ARGS --set A.mst_clk=1

Only numbers are printed. Needs `unicorn` and the unpacked v1.66 images.
"""

from __future__ import annotations

import argparse
import itertools
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

SELECTOR = 0xC01DC280  # VERIFIED (listing and `check`): `select(obj, out)`
AFTER_SELECT = 0xC01E8204  # in the note-on routine `0xC01E81DC`, right after the call
# VERIFIED (listing): the fields of the pattern voice object the selector reads.
FIELD_OFFSETS = {
    "direction": 0x20,
    "poly": 0x28,
    "zigzag": 0x2C,
    "step": 0x40,
    "keys": 0x844,
    "octaves": 0x848,
    "extra": 0x84C,
}
COUNT_OFFSET = 0x200  # the note count in the output buffer, after the positions
RNG_A, RNG_B = 0xC052B8B8, 0xC053B608  # VERIFIED (listing): the two words of the generator
UP, DOWN, UPDOWN, DOWNUP, RANDOM = range(5)


@dataclass(frozen=True)
class Step:
    """Selector inputs. `keys` = held keys; the pool is `octaves + 1` copies of the chord plus its
    lowest `extra` keys one octave higher."""

    direction: int = UP
    poly: int = 0
    zigzag: int = 0
    step: int = 0
    keys: int = 1
    octaves: int = 0
    extra: int = 0

    @property
    def pool(self) -> int:
        return self.keys * (self.octaves + 1) + min(self.keys, self.extra)


def zigzag(k: int) -> int:
    """`0, 2, 1, 3, 2, 4, ...`: two forward, one back."""
    return (k >> 1) + 2 * (k & 1)


def updown(step: int, size: int, zig: bool) -> int:
    """Position `0..size` of an Up/Down walk (`0xC01DC17C`, poly copy `0xC01DC744`)."""
    if size <= 1:
        return 0
    if not zig:
        cycle = 2 * size - 2
        pos = step % cycle
        return cycle - pos if pos >= size else pos
    if size == 2:
        return step & 1
    if size == 3:
        return 2 * (step & 1)
    cycle = 4 * (size - 3)
    half = cycle // 2
    pos = step % cycle
    if pos < half:
        return zigzag(pos) % size
    return size - 1 - zigzag(pos - half) % size


def next_random(a: int, b: int) -> tuple[int, int, int]:
    """One draw of the generator: `(a, b, byte)`."""
    a = (a * 0x0BB38435 + 0x3619636B) & 0xFFFFFFFF or 0x3619636B
    if b == 0:
        b = 0x24CE
    else:
        b = ((b << 1) ^ (0x1D872B41 if b & 0x80000000 else 0)) & 0xFFFFFFFF
    return a, b, (a + b) & 0xFF


def position(s: Step, size: int, byte: int) -> int:
    """Position among `size` choices for the direction of `s`."""
    walked = zigzag(s.step) if s.zigzag == 1 else s.step
    if s.direction == UP:
        return walked % size
    if s.direction == DOWN:
        return size - 1 - walked % size
    if s.direction == UPDOWN:
        return updown(s.step, size, s.zigzag == 1)
    if s.direction == DOWNUP:
        return size - 1 - updown(s.step, size, s.zigzag == 1)
    return byte * size >> 8


def select(s: Step, byte: int = 0) -> list[int]:
    """Pool positions the step plays, `out[i]` as the ARM writes them. `byte` feeds Random."""
    if not s.poly:
        return [position(s, s.pool, byte)] if s.pool > 0 else []
    # Poly: a window of `keys` consecutive pool positions; the direction walks its offset.
    offsets = s.pool - s.keys + 1
    offset = 0
    if offsets > 1 and s.direction != DOWNUP:  # direction 3 has no walk in Poly
        offset = position(s, offsets, byte)
    out = list(range(s.keys))
    for i in range(offset):
        out[i % s.keys] += s.keys
    return out


def pool_note(index: int, chord: list[int]) -> int:
    """MIDI note of a pool position: `chord[i % n]` plus `i // n` octaves (chord ascending)."""
    octave, key = divmod(index, len(chord))
    return chord[key] + 12 * octave


def grid():
    """The `check` grid: every direction, both flags, small chords and ranges, two periods."""
    for direction, poly, zig, keys, octaves in itertools.product(
        range(5), (0, 1), (0, 1), range(1, 6), range(4)
    ):
        for extra in range(keys):
            base = Step(direction, poly, zig, 0, keys, octaves, extra)
            for step in range(4 * max(base.pool, 3)):
                yield Step(direction, poly, zig, step, keys, octaves, extra)


def arm_select(emu, obj: int, out: int, s: Step) -> list[int]:  # noqa: ANN001  # pragma: no cover
    """The ARM routine on the fields of `s`."""
    import arm_steady as ast

    for name, offset in FIELD_OFFSETS.items():
        emu.write32(obj + offset, getattr(s, name))
    emu.write32(out + COUNT_OFFSET, 0)
    ast.call_preserving(emu, SELECTOR, obj, out)
    return [emu.read32(out + 4 * i) for i in range(emu.read32(out + COUNT_OFFSET))]


def check(code: Path, sram: Path, cache: Path | None) -> tuple[int, list]:  # pragma: no cover
    """`(cases, mismatches)` of the model against the ARM routine."""
    import arm_edit_capture as aec
    import arm_zone_capture as zc

    emu = zc.prepare(code, sram, cache).emu
    if not any(b <= aec.SCRATCH <= e for b, e, _ in emu.uc.mem_regions()):
        emu.uc.mem_map(aec.SCRATCH, 0x2000)
    obj, out = aec.SCRATCH, aec.SCRATCH + 0x1000
    cases, bad = 0, []
    for s in grid():
        byte = 0
        if s.direction == RANDOM:
            _, _, byte = next_random(emu.read32(RNG_A), emu.read32(RNG_B))
        got, want = arm_select(emu, obj, out, s), select(s, byte)
        cases += 1
        if got != want:
            bad.append((s, got, want))
    return cases, bad


def boot(ns, patches: list[str]):  # noqa: ANN001  # pragma: no cover - needs the local firmware
    """The harness booted on the patched program: `(emu, rig, recorder, load message rows)`."""
    import arm_arp_events as ev
    import arm_arp_flag_trace as ft
    import arm_dsp_capture as dc
    import arm_keydown as kd
    import arm_program_load as apl
    import arm_screens as sc
    import arm_voice_gate as vg

    program = ft.apply_patches(ns.program.read_bytes(), patches)
    session = sc.Session(ns.image, ns.sram)
    session.load_eeproms(apl.build_image(ns.eeprom.read_bytes(), program, "arp select"))
    kd.install_board_present(session.emu)
    session.boot()
    emu = session.emu
    rig = kd.Rig(emu, kd.Uart2().install(emu))
    emu.install_dsp_ports()
    dc.install_dsp_ack(emu)
    vg.install_spi_neutral(emu)
    rec = ev.Recorder(emu, ns.tempo)
    rows = dc.run_phase(rig, dc.LOAD_TICKS, "load") + dc.run_phase(rig, dc.IDLE_TICKS, "idle")
    return emu, rig, rec, rows


def fields(ns) -> list[dict]:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    """Selector inputs and outputs of a recalled, patched program while a chord is held; with
    `--again` the chord is released for that long and pressed a second time."""
    import arm_arp_events as ev
    import arm_keydown as kd
    import arm_steady as ast
    import arm_sy_voice as sv

    emu, rig, rec, _rows = boot(ns, ns.set or [])
    calls: list[dict] = []
    pending: dict = {}
    ticks = [0]

    def entry(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        obj = emu.reg(0)
        pending.clear()
        pending["tick"], pending["obj"] = ticks[0], f"{obj:#x}"
        pending.update({n: emu.read32(obj + o) for n, o in FIELD_OFFSETS.items()})
        pending["out"] = emu.reg(1)

    def done(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        out = pending.pop("out", None)
        if out is None:
            return
        count = min(emu.read32(out + COUNT_OFFSET), 128)
        calls.append({**pending, "positions": [emu.read32(out + 4 * i) for i in range(count)]})

    for pc, fn in ((SELECTOR, entry), (AFTER_SELECT, done)):
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, fn, begin=pc, end=pc)

    def run(seconds: float) -> None:
        for _ in range(int(seconds * ev.TICK_HZ)):
            ast.run_ticking(emu, ev.INSNS_PER_TICK, per_tick=ev.INSNS_PER_TICK)
            sv.pump(emu)
            ticks[0] += 1

    def hold() -> None:
        for key in ns.keys:
            rig.send(kd.note_on(key, 100))
        run(ns.seconds)

    rec.restart_masters()
    ast.run_ticking(emu, ev.INSNS_PER_TICK * 3, per_tick=ev.INSNS_PER_TICK)
    hold()
    if ns.again is not None:
        for key in ns.keys:
            rig.send(kd.note_off(key))
        calls.append({"released": ns.again})
        run(ns.again)
        calls.append({"pressed": ticks[0]})
        hold()
    return calls


def message_key(row: str) -> str:
    """A message row without its phase and tick: chip, core, address, word and sender."""
    return " ".join(row.split()[2:])


def differing(a: list[str], b: list[str]) -> list[tuple[str, int]]:
    """Messages (with counts) that one of two captures has more often than the other."""
    left, right = Counter(map(message_key, a)), Counter(map(message_key, b))
    return sorted(((left - right) + (right - left)).items())


def gate(ns) -> tuple[int, list]:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    """DSP messages of a held chord in Gate mode with RANGE 0 against RANGE 127."""
    import arm_dsp_capture as dc
    import arm_keydown as kd

    captures = []
    for value in (0, 127):
        patches = [*(ns.set or []), "A.run=1", "A.mode=2", f"A.range={value}"]
        _emu, rig, _rec, rows = boot(ns, patches)

        def press(rig=rig) -> None:
            for key in ns.keys:
                rig.send(kd.note_on(key, 100))

        keys = dc.run_phase(rig, int(ns.seconds * 1000), "keys", action=press)
        captures.append(rows + keys)
    return len(captures[0]), differing(*captures)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    for name in ("check", "fields", "gate"):
        p = sub.add_parser(name)
        p.add_argument("image", type=Path)
        p.add_argument("sram", type=Path)
    sub.choices["check"].add_argument("--cache", type=Path)
    for p in (sub.choices["fields"], sub.choices["gate"]):
        p.add_argument("--eeprom", type=Path, required=True)
        p.add_argument("--program", type=Path, required=True)
        p.add_argument("--set", nargs="*", help="patches, e.g. A.mode=1 (ns4_arp_modes fields)")
        p.add_argument("--keys", type=int, nargs="+", default=[60, 64, 67])
        p.add_argument("--tempo", type=float, default=300.0)
        p.add_argument("--seconds", type=float, default=0.4)
    sub.choices["fields"].add_argument("--again", type=float, help="release this long, repress")
    ns = ap.parse_args(argv)
    if ns.command == "check":
        cases, bad = check(ns.image, ns.sram, ns.cache)
        print(f"{cases} cases, {len(bad)} mismatches")
        for row in bad[:20]:
            print(*row)
        return 1 if bad else 0
    if ns.command == "gate":
        total, diff = gate(ns)
        print(f"{total} messages at RANGE 0, {len(diff)} kinds differ at RANGE 127")
        for row in diff[:20]:
            print(*row)
        return 0
    for call in fields(ns):
        print(" ".join(f"{k}={v}" for k, v in call.items()))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
