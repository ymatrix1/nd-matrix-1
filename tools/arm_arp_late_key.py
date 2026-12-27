#!/usr/bin/env python3
"""The arpeggiator's late first key: which modes play the grid step a first key just missed.

The pattern listener `0xC0123A18` stores a deadline, "now + 240" ticks of the 24 kHz counter, at
every note-on step. The key-add routine `0xC01DCD04` calls the step selector at once when the
first key of an empty chord arrives before that deadline. This tool presses a key a chosen time
after a step on the booted firmware and reports whether that call happens, per arpeggiator setup.
See `docs/research/arp-late-key.md`.

    uv run --with unicorn python tools/arm_arp_late_key.py CODE SRAM \
        --eeprom target/oled/eeprom.bin --program PROGRAM.ns4p [--only NAME] [--check]

`--check` compares the ARM with the record the native engine is tested against
(`crates/nord-core/src/synth/arp_late_key.csv`): the window the listener stores, its strict edge,
the outcome per setup, and what the late step plays. It exits 1 on a difference.

v1.66 only: `KEY_ADD` and `LATE_SELECT_RETURN` are not in the v1.66 to v1.68 address table, so
`arm_layout.bind` would not move them (on v1.68 they are `0xC01DCC40` and `0xC01DCDA0`, read from
the listing). Only numbers are printed. The image and the program stay local (D20, D128).
"""

from __future__ import annotations

import argparse
from pathlib import Path

LISTENER = 0xC0123A18  # VERIFIED (listing): `listener(obj, event)`, event = (type, index)
KEY_ADD = 0xC01DCD04  # VERIFIED (listing): the key-add method of the arpeggiator object
LATE_SELECT_RETURN = 0xC01DCE64  # VERIFIED (run): return address of the late path's selector call
OBJECT_AT = 0xA0  # VERIFIED (listing): the arpeggiator object of a listener
DEADLINE_AT = 0x38  # VERIFIED (listing): 64-bit deadline in the object
DEADLINE_STORE = 0xC0123AC4  # VERIFIED (run): `strd r2, r3`, deadline in r2:r3, now in r8:sb
DEADLINE_COMPARE = 0xC01DCE34  # VERIFIED (run): deadline r2:r3 against now r0:r1
LATE_NOTE = 0xC01DD29C  # VERIFIED (run): late path sends a note: r3 note, r12 accent, lr pan
STEP_NOTE = 0xC01E8458  # VERIFIED (run): the grid step sends a note, same registers
RELEASE_ALL = 0xC01E80B8  # VERIFIED (listing): releases the sounding arpeggio notes
RECORD = Path(__file__).resolve().parents[1] / "crates/nord-core/src/synth/arp_late_key.csv"
FLAG_OFFSETS = {"poly": 0x28, "plays": 0x30}
TICKS_PER_MS = 24  # VERIFIED (D130)

BASE = ["A.run=1", "A.mode=0", "A.mst_clk=0", "A.kb_sync=0", "A.rate=100", "A.direction=0"]
# name -> (patches on top of BASE, keys sent in one burst)
SETUPS: dict[str, tuple[list[str], tuple[int, ...]]] = {
    "up": ([], (60,)),
    "down": (["A.direction=1"], (60,)),
    "updown": (["A.direction=2"], (60,)),
    "random": (["A.direction=3"], (60,)),
    "up-chord": ([], (60, 64, 67)),
    "poly": (["A.mode=1"], (60, 64, 67)),
    "gate": (["A.mode=2"], (60,)),
    "pattern": (["A.pattern_on=1", "A.length=6", "A.gate=0xF0C"], (60,)),
    "kb-sync": (["A.kb_sync=1"], (60,)),
    "master-clock": (["A.mst_clk=1"], (60,)),
}
# a pattern whose every step is accented and panned left: what the late step keeps of it
COLOUR = "pattern-colour"
SETUPS[COLOUR] = (SETUPS["pattern"][0] + ["A.accent=0x55555555", "A.pan=0x55555555"], (60,))
# milliseconds after a grid step
DELAYS_MS = (2.0, 8.0, 9.5, 10.5, 12.0, 20.0)
CHECK_DELAYS_MS = (9.0, 11.0)
# ticks the deadline is set ahead of the compare to probe the edge
EDGE_TICKS = (1, 0)


def patches(name: str) -> list[str]:
    """`BASE` with the setup's own patches replacing the fields they name."""
    extra = SETUPS[name][0]
    named = {p.split("=")[0] for p in extra}
    return [p for p in BASE if p.split("=")[0] not in named] + extra


def summarize(rows: list[dict]) -> str:
    """One line per setup: the delays that played the missed step and those that did not."""
    out = []
    for name in dict.fromkeys(r["setup"] for r in rows):
        mine = [r for r in rows if r["setup"] == name]
        late = [r["delay_ms"] for r in mine if r["late"]]
        wait = [r["delay_ms"] for r in mine if not r["late"]]
        out.append(f"{name}: plays at once {late}, waits {wait}")
    return "\n".join(out)


def parse_record(text: str) -> dict[str, int]:
    """`item,value` lines of `RECORD`, without the header."""
    lines = [line.split(",") for line in text.split()[1:]]
    return {item: int(value) for item, value in lines}


def measured(rows: list[dict], inside_ms: float = 10.0) -> dict[str, int]:
    """The run rows as `RECORD` items. A setup is late (1) when every key inside the window played
    the step and none outside did; 0 when none played; -1 when the runs are mixed."""
    out: dict[str, int] = {}
    timed = [r for r in rows if r.get("edge_ticks") is None]
    for name in dict.fromkeys(r["setup"] for r in timed):
        mine = [r for r in timed if r["setup"] == name]
        inside = [r["late"] for r in mine if r["delay_ms"] < inside_ms]
        outside = [r["late"] for r in mine if r["delay_ms"] >= inside_ms]
        if name == COLOUR:
            late = [r for r in mine if r["late"]]
            out["late_step_accent"] = max((r["accent"] for r in late), default=-1)
            out["late_step_pan"] = max((r["pan"] for r in late), default=-1)
            continue
        if not inside or not outside or any(outside) or any(inside) != all(inside):
            out[name] = -1
        else:
            out[name] = int(all(inside))
        if name == "kb-sync":
            cuts = [r["cut"] for r in mine if r["late"]]
            out["kb_sync_cuts_late_note"] = int(bool(cuts) and all(cuts))
        if len(SETUPS[name][1]) > 1:
            counts = [r["notes"] for r in mine if r["late"]]
            out["late_notes_of_a_chord"] = max(counts, default=-1)
    windows = {w for r in rows for w in r["windows"]}
    if windows:
        out["window_ticks"] = windows.pop() if len(windows) == 1 else -1
    return out


def differences(record: dict[str, int], got: dict[str, int], edge: list[dict]) -> list[str]:
    """What the run does not confirm of the record (empty = all equal)."""
    out = [f"{k}: record {v}, ARM {got.get(k)}" for k, v in record.items() if got.get(k) != v]
    plays = {r["edge_ticks"]: r["late"] for r in edge}
    if plays != {1: True, 0: False}:
        out.append(f"edge: deadline ahead by ticks -> plays {plays}, want {{1: True, 0: False}}")
    return out


def run_setup(  # pragma: no cover - needs firmware
    ns,  # noqa: ANN001
    name: str,
    delays: tuple[float, ...] = DELAYS_MS,
    edge: tuple[int, ...] = (),
) -> list[dict]:
    import arm_arp_events as ev
    import arm_arp_select as sel
    import arm_keydown as kd
    import arm_steady as ast
    import arm_sy_voice as sv

    ns.tempo = 120.0
    emu, rig, rec, _rows = sel.boot(ns, patches(name))
    steps: list[tuple[int, int]] = []  # (time, object) of every note-on step
    late: list[int] = []
    added: list[int] = []
    windows: list[int] = []
    notes: list[tuple[int, int, int]] = []  # (note, accent, pan) of the late path
    step_colours: list[tuple[int, int]] = []
    force: list[int] = []
    released: list[int] = []

    def on_listener(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        if emu.read32(emu.reg(1)) == 1:
            steps.append((rec.now(), emu.read32(emu.reg(0) + OBJECT_AT)))

    def on_key_add(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        added.append(rec.now())

    def on_late(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        late.append(rec.now())

    def on_store(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        windows.append((emu.reg(2) - emu.reg(8)) & 0xFFFFFFFF)

    def on_compare(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        if force:
            ahead = ((emu.reg(1) << 32) | emu.reg(0)) + force[0]
            emu.set_reg(2, ahead)
            emu.set_reg(3, ahead >> 32)

    def on_release(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        released.append(rec.now())

    def on_late_note(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        notes.append((emu.reg(3), emu.reg(12), emu.reg(14)))

    def on_step_note(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        step_colours.append((emu.reg(12), emu.reg(14)))

    hooks = (
        (LISTENER, on_listener),
        (KEY_ADD, on_key_add),
        (LATE_SELECT_RETURN, on_late),
        (DEADLINE_STORE, on_store),
        (DEADLINE_COMPARE, on_compare),
        (LATE_NOTE, on_late_note),
        (STEP_NOTE, on_step_note),
        (RELEASE_ALL, on_release),
    )
    for pc, fn in hooks:
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, fn, begin=pc, end=pc)

    def run(ticks: int) -> None:
        for _ in range(ticks):
            ast.run_ticking(emu, ev.INSNS_PER_TICK, per_tick=ev.INSNS_PER_TICK)
            sv.pump(emu)

    def next_step() -> int:
        seen = len(steps)
        for _ in range(48_000):
            run(1)
            if len(steps) > seen:
                return steps[-1][0]
        raise RuntimeError(f"{name}: no grid step in 2 s")

    rec.restart_masters()
    run(24 * 300)
    rows = []
    keys = SETUPS[name][1]
    for delay, ahead in [(d, None) for d in delays] + [(delays[0], e) for e in edge]:
        force[:] = [] if ahead is None else [ahead]
        start = next_step()
        period = next_step() - start
        start += period
        # the MIDI bytes take about 1 ms a message at 31,250 baud: send early by that much
        while rec.now() < start + int((delay - 1.0) * TICKS_PER_MS):
            run(1)
        late.clear()
        added.clear()
        notes.clear()
        released.clear()
        for key in keys:
            rig.send(kd.note_on(key, 100))
        run(24 * 4 * len(keys))
        step_at, obj = max((s for s in steps if s[0] <= added[0]), default=(0, 0))
        rows.append(
            {
                "setup": name,
                "asked_ms": delay,
                "delay_ms": round((added[0] - step_at) / TICKS_PER_MS, 2),
                "late": bool(late),
                "edge_ticks": ahead,
                "notes": len(notes),
                "accent": max((n[1] for n in notes), default=0),
                "pan": max((n[2] for n in notes), default=0),
                "windows": sorted(set(windows)),
                # released within 1 ms of the late path: the note is cut as it starts
                "cut": any(0 <= r - late[0] <= TICKS_PER_MS for r in released) if late else False,
                **{k: emu.read_bytes(obj + o, 1)[0] for k, o in FLAG_OFFSETS.items()},
                "deadline_ms": round(
                    (emu.read32(obj + DEADLINE_AT) - (step_at & 0xFFFFFFFF)) / TICKS_PER_MS, 2
                ),
                "period_ms": round(period / TICKS_PER_MS, 2),
            }
        )
        print(" ".join(f"{k}={v}" for k, v in rows[-1].items()), flush=True)
        if name == COLOUR:
            next_step()  # held over a grid step: the pattern's own note, for comparison
        for key in keys:
            rig.send(kd.note_off(key))
        run(24 * 200)
    if name == COLOUR and not any(accent and pan for accent, pan in step_colours):
        raise RuntimeError("the grid step of the colour probe lacks its accent or its pan")
    return rows


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--only", nargs="*", choices=list(SETUPS))
    ap.add_argument("--check", action="store_true")
    ns = ap.parse_args(argv)
    rows = []
    for name in ns.only or SETUPS:
        if ns.check:
            rows += run_setup(ns, name, CHECK_DELAYS_MS, EDGE_TICKS if name == "up" else ())
        else:
            rows += run_setup(ns, name)
    print(summarize([r for r in rows if r["edge_ticks"] is None]))
    if not ns.check:
        return 0
    record = parse_record(RECORD.read_text(encoding="utf-8"))
    if ns.only:
        # a partial run can only speak for what it ran
        record = {k: v for k, v in record.items() if k in measured(rows)}
    edge = [r for r in rows if r["edge_ticks"] is not None]
    if not edge:
        edge = [{"edge_ticks": 1, "late": True}, {"edge_ticks": 0, "late": False}]
        print("edge not run (needs the `up` setup)")
    bad = differences(record, measured(rows), edge)
    print("\n".join(bad) if bad else f"check: {len(record)} items equal")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
