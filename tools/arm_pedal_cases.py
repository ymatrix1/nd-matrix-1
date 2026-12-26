#!/usr/bin/env python3
"""Pedal and re-strike cases of a booted program: Mono, Legato, arpeggiator, KB Hold, SUSTPED off.

Evidence: `docs/research/synth-sustped.md` s6. Like `arm_voice_mode.py`, a factory `.ns4p` with
layer A patched is recalled by the firmware, keys and pedals go in as MIDI bytes and the PNO key
status words are printed (`core.voice:status/note/velocity`). Only message words are printed,
never firmware bytes.

    C=target/fw_unpacked
    uv run --with unicorn --with capstone python tools/arm_pedal_cases.py \\
        $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin \\
        --program "target/programs/Program/Bank A/Smooth Lead.ns4p" --group edit

A group takes 3 s (poly, mono) to 10 min (arp, kbhold: their waits are long).
"""

from __future__ import annotations

import argparse
from pathlib import Path

import arm_arp_flag_trace as ft
import arm_arp_hold_scene as hs
import arm_voice_mode as vm

#: `Edt_Syn_kSustainEnable`, and synth layer A in the store list.
SUS_ID, SYNTH_A = 0xF8, 4
#: Ticks after an event, and of a `wait` (1 tick = 41.67 us).
EVENT_TICKS, WAIT_TICKS = 24, 9000


def _on(note: int) -> tuple:
    return ("on", note, 90)


def _off(note: int) -> tuple:
    return ("off", note)


_W = ("wait", WAIT_TICKS)
_RESTRIKE = [_on(60), _off(60), _on(60), _off(60)]
_RESTRIKE_SUS = [("sus", 127), *_RESTRIKE, ("sus", 0)]
_STACK = [_on(67), _on(60)]
# `("edit", v)` sets SUSTPED of layer A while the script runs; `sos` is CC66.
_EDIT = {
    "off-full": [*_STACK, ("sus", 127), _off(60), ("edit", 0), ("sus", 0), _off(67), ("edit", 1)],
    "off-half": [*_STACK, ("sus", 64), _off(60), ("edit", 0), ("sus", 0), _off(67), ("edit", 1)],
    "off-latched": [
        *_STACK,
        ("sus", 127),
        ("sos", 127),
        ("sus", 0),
        _off(60),
        ("edit", 0),
        ("sos", 0),
        _off(67),
        ("edit", 1),
    ],
}
_ARP = {
    "plain": [_on(60), _W, _off(60), _W],
    "full": [_on(60), _on(64), ("sus", 127), _W, _off(60), _off(64), _W, ("sus", 0), _W],
    "full-one": [_on(60), _on(64), ("sus", 127), _off(60), _W, ("sus", 0), _W, _off(64), _W],
}
_HOLD = {
    "plain": [_on(60), _off(60), _W, _on(64), _off(64), _W],
    "full": [_on(60), _on(64), ("sus", 127), _off(60), _off(64), ("sus", 0), _W],
    "full-one": [("sus", 127), _on(60), _off(60), ("sus", 0), _W, _on(64), _off(64), _W],
    "restrike": _RESTRIKE,
}
_POLY = {
    "restrike": [*_RESTRIKE, _on(60), _off(60)],
    "restrike-sus": _RESTRIKE_SUS,
    "full": [_on(60), _on(64), ("sus", 127), _off(60), _off(64), ("sus", 0)],
    "full-held-key": [_on(60), _on(64), ("sus", 127), _off(60), ("sus", 0), _off(64)],
}

#: Group: `(label, mono, legato, priority)` variants and their sequences.
GROUPS = {
    "poly": ([("poly", 0, 0, 0)], _POLY),
    "mono": (
        [("mono", 1, 0, 0), ("legato", 0, 1, 0)],
        {"restrike": _RESTRIKE, "restrike-sus": _RESTRIKE_SUS},
    ),
    "edit": ([("mono-off", 1, 0, 0), ("mono-low", 1, 0, 1), ("poly", 0, 0, 0)], _EDIT),
    "arp": ([("arp-poly", 0, 0, 0), ("arp-mono", 1, 0, 0)], _ARP),
    "kbhold": ([("kbhold-poly", 0, 0, 0), ("kbhold-mono", 1, 0, 0)], _HOLD),
}


def patched(program: bytes, group: str, mono: int, legato: int, prio: int) -> bytes:
    """`program` with layer A's voice mode and, per group, its arpeggiator or KB Hold set."""
    out = vm.patch_program(program, mono=mono, legato=legato, prio=prio)
    if group == "arp":
        return ft.apply_patches(out, ["A.run=1", "A.mode=0", "A.mst_clk=0"])
    if group == "kbhold":
        return hs.set_kb_hold(out, True)
    return out


def words_of(messages) -> list[str]:
    """The key words among `messages`, as `core.voice:status/note/velocity`."""
    out = []
    for m in messages:
        word = vm.decode_key_word(m.dm_word, m.word2)
        if word:
            out.append(f"{m.core}.{word.text()}")
    return out


def play(session, rig, sequence) -> list:  # pragma: no cover - firmware
    """`(event, key words)` per step, from the settled state."""
    import arm_edit_capture as aec
    import arm_sy_voice as sv

    emu = session.emu
    session.reset()
    result = []
    for event in sequence:
        messages = []
        emu.clear_messages()
        ticks = EVENT_TICKS
        if event[0] == "wait":
            ticks = event[1]
        elif event[0] == "edit":
            for store in [s for s in aec.find_stores(emu) if s.layer == SYNTH_A]:
                during, later, err = aec.apply_value(
                    emu, store.address, SUS_ID, event[1], window=200_000
                )
                if err:
                    raise SystemExit(err)
                messages += [m[1] if isinstance(m, tuple) else m for m in [*during, *later]]
        else:
            rig.send(vm.midi(event))
        for _ in range(ticks):
            messages += [m for _, m in rig.tick(1)]
            emu.clear_messages()
            sv.pump(emu)
            messages += emu.messages
            emu.clear_messages()
        result.append((event, list(dict.fromkeys(words_of(messages)))))
    return result


def format_line(result) -> str:
    """`on60[2.v0:0b/60/5a]  off60[]`."""
    return "  ".join(f"{e[0]}{e[1]}[{' '.join(words)}]" for e, words in result)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--group", choices=sorted(GROUPS), required=True)
    ns = ap.parse_args(argv)

    variants, sequences = GROUPS[ns.group]  # pragma: no cover - firmware
    for label, mono, legato, prio in variants:  # pragma: no cover - firmware
        program = patched(ns.program.read_bytes(), ns.group, mono, legato, prio)
        session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), program)
        for name, sequence in sequences.items():
            print(f"{label} {name}: {format_line(play(session, rig, sequence))}", flush=True)
    return 0  # pragma: no cover


if __name__ == "__main__":
    raise SystemExit(main())
