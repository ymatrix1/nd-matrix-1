#!/usr/bin/env python3
"""The arpeggiator and Gate mode under KB Hold and Layer Scene II, run in the booted firmware.

Evidence: `docs/research/arp-hold-scene.md`. A recalled program gets a script of key and panel
events; after every `wN` the tool prints the synth section's scene view, the firmware's KB Hold
value, the notes the ARM keyed on, the gate length of the arpeggio steps and, in Gate mode, the
share of time the gate floats are open.

    ARGS="target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program SmoothLead.ns4p"
    ARP="A.run=1 A.mode=0 A.pattern_on=0 A.mst_clk=0 A.rate=100"
    uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --hold 1 --set $ARP \
        --script +60,+64,+67,w300,-60,-64,-67,w300,scene,w500,+72,w500,scene,w500

Script items: `+n` key down, `-n` key up, `scene` (Layer Scene II button), `hold` (KB Hold
button), `wN` run N ms and report. Only numbers are printed. `--messages OUT` also writes every
DSP message as `tick chip core address value` (keep it under `target/`, never commit it): compare
two runs with `diff <(cut -d' ' -f2- A | sort) <(cut -d' ' -f2- B | sort)`. Needs `unicorn` and
v1.66.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from arm_program_globals import PAYLOAD_START
from arm_program_perf import FIELDS

# VERIFIED (run): panel matrix positions `(strobe, port, bit)`. `scene` moves every section view
# to the scene II words; `hold` toggles edit 0x100 (both printed by this tool).
PANEL = {"scene": (0x02, 0, 6), "hold": (0x20, 1, 2)}
HOLD_EDIT = 0x100  # `Edt_SynCom_kKbdHoldEnableCommon` (`arm-edit-params.csv`)
# EMPIRICAL (run, Sidechain Whl II with the three arpeggiators on): the status byte of a key word
# holds the layer in bits 5..6 (0 = A, 1 = B, 2 = C); bits 0..1 are set for a note-on.
KEY_ON_MASK = 0x03
# VERIFIED (`docs/research/gate-float-consumer.md`): the layer A gate float of ORG core 1.
GATE_WORD, GATE_OPEN = 0xC1396, 0x3F800000
PANEL_MS = 80


def set_kb_hold(program: bytes, on: bool) -> bytes:
    """`program` (a `.ns4p`) with the stored common KB Hold switch set."""
    (bit,) = next(f for f in FIELDS if f.name == "kb_hold").bits
    index, mask = PAYLOAD_START + bit // 8, 0x80 >> bit % 8
    out = bytearray(program)
    out[index] = out[index] | mask if on else out[index] & ~mask
    return bytes(out)


def clear_layer_hold(program: bytes, layer: str) -> bytes:
    """`program` with the KB Hold switch of synth layer `layer` (A, B or C) off."""
    bits = next(f for f in FIELDS if f.name == "synth_hold_layer").bits
    bit = bits["ABC".index(layer)]
    out = bytearray(program)
    out[PAYLOAD_START + bit // 8] &= ~(0x80 >> bit % 8)
    return bytes(out)


def parse_script(text: str) -> list[tuple[str, int]]:
    """`(kind, value)` per item: `on` / `off` a note, `panel` (index in `PANEL`), `wait` in ms."""
    out: list[tuple[str, int]] = []
    for item in text.split(","):
        if item[:1] in "+-" and item[1:].isdigit():
            out.append(("on" if item[0] == "+" else "off", int(item[1:])))
        elif item[:1] == "w" and item[1:].isdigit():
            out.append(("wait", int(item[1:])))
        elif item in PANEL:
            out.append(("panel", list(PANEL).index(item)))
        else:
            raise ValueError(f"unknown script item {item!r}")
    return out


def is_on(status: int) -> bool:
    return status & KEY_ON_MASK != 0


def layer_of(status: int) -> str:
    return "ABC?"[status >> 5 & 3]


def by_layer(words: list[tuple[int, int, int, int]]) -> dict[str, list[tuple[int, int, int, int]]]:
    """The `(tick, voice, status, note)` key words of each layer, in order."""
    out: dict[str, list[tuple[int, int, int, int]]] = {}
    for word in words:
        out.setdefault(layer_of(word[2]), []).append(word)
    return out


def gate_fractions(words: list[tuple[int, int, int, int]]) -> list[float]:
    """Note length over step length for every step of one layer's key words.

    A step ends at the next note-on; a note-off is the same voice and note without the on bits.
    Steps without an off (tied, or cut by the capture) are left out.
    """
    out: list[float] = []
    ons = sorted({t for t, _, status, _ in words if is_on(status)})
    for start, end in zip(ons, ons[1:], strict=False):
        started = {(v, n) for t, v, status, n in words if t == start and is_on(status)}
        offs = [t for t, v, status, n in words if not is_on(status) and (v, n) in started]
        inside = [t for t in offs if start < t < end]
        if inside:
            out.append((min(inside) - start) / (end - start))
    return out


def gate_duty(writes: list[tuple[int, int]]) -> float | None:
    """Share of time the gate is open between the first and the last opening `(tick, word)`."""
    edges: list[tuple[int, bool]] = []
    for tick, word in writes:
        level = word == GATE_OPEN
        if not edges or edges[-1][1] != level:
            edges.append((tick, level))
    rises = [i for i, (_, level) in enumerate(edges) if level]
    if len(rises) < 2:
        return None
    first, last = rises[0], rises[-1]
    open_ticks = sum(edges[i + 1][0] - edges[i][0] for i in range(first, last) if edges[i][1])
    return open_ticks / (edges[last][0] - edges[first][0])


def report(words, writes, steps=()) -> str:  # noqa: ANN001
    """One line per capture: the notes keyed on per layer, the gate numbers and the arpeggio step
    indices the firmware's step selector was called with."""
    layers = []
    for layer, rows in sorted(by_layer(words).items()):
        ons = [n for _, _, status, n in rows if is_on(status)]
        fractions = sorted({round(f, 2) for f in gate_fractions(rows)})
        layers.append(f"{layer}: keyed on {sorted(set(ons))}, arp gate {fractions}")
    duty = gate_duty(writes)
    return (
        f"key words {len(words)}; {'; '.join(layers) or 'no layer'}; "
        f"gate-mode duty {None if duty is None else round(duty, 2)} ({len(writes)} float writes); "
        f"arp step {f'{min(steps)}..{max(steps)}' if steps else None}"
    )


def run(ns) -> list[str]:  # noqa: ANN001  # pragma: no cover - needs the local firmware
    """The report lines of the script on the recalled, patched program."""
    import arm_arp_events as ev
    import arm_arp_flag_trace as ft
    import arm_arp_select as sel
    import arm_edit_capture as aec
    import arm_keydown as kd
    import arm_keys as ak
    import arm_program_load as apl
    import arm_steady as ast
    import arm_sy_voice as sv
    import arm_voice_mode as vm
    import arm_zones as az

    def held_byte(keys, port):  # noqa: ANN001
        # Polarity-correct: idle 0, held 1 (`firmware-gesture-timings.md` s4).
        return sum(1 << b for s, p, b in keys.held if s == keys.strobe and p == port)

    ak.KeyMatrix.port_byte = held_byte
    program = set_kb_hold(ft.apply_patches(ns.program.read_bytes(), ns.set or []), bool(ns.hold))
    for layer in ns.no_layer_hold or []:
        program = clear_layer_hold(program, layer)
    session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), program)
    emu = session.emu
    steps: list[int] = []
    messages: list[str] = []

    def on_select(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        steps.append(emu.read32(emu.reg(0) + sel.FIELD_OFFSETS["step"]))

    rec = ev.Recorder(emu, ns.tempo)
    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_select, begin=sel.SELECTOR, end=sel.SELECTOR)
    rec.restart_masters()
    ast.run_ticking(emu, ev.INSNS_PER_TICK * 3, per_tick=ev.INSNS_PER_TICK)
    emu.clear_messages()
    now, words, writes, lines, pending = 0, [], [], [], []
    ticks_per_ms = ev.TICK_HZ // 1000

    def wait(ms: int) -> None:
        nonlocal now
        for _ in range(ms * ticks_per_ms):
            ast.run_ticking(emu, ev.INSNS_PER_TICK, per_tick=ev.INSNS_PER_TICK)
            sv.pump(emu)
            for m in emu.messages:
                if ns.messages:
                    row = f"{now} {m.chip} {m.core} {m.dm_word:#x} {m.word2:#010x}"
                    messages.append(row)
                word = vm.decode_key_word(m.dm_word, m.word2)
                if word:
                    words.append((now, word.voice, word.status, word.note))
                elif m.dm_word == GATE_WORD:
                    writes.append((now, m.word2))
            emu.clear_messages()
            now += 1

    for kind, value in parse_script(ns.script):
        if kind == "wait":
            wait(value)
            view = apl.section_words(emu.read32, az.setup_object(emu))["synth"][:2]
            stores = aec.find_stores(emu)
            cells = (aec.value_cell(emu, s.address, HOLD_EDIT) for s in stores)
            hold = sorted({emu.read32(c) for c in cells if c})
            lines.append(f"after {' '.join(pending)}: scene view {view}, KB Hold {hold}")
            lines.append("  " + report(words, writes, steps))
            steps.clear()
            words.clear()
            writes.clear()
            pending = []
            continue
        if kind == "panel":
            name = list(PANEL)[value]
            pending.append(name)
            session.keys.press(*PANEL[name])
            wait(PANEL_MS)
            session.keys.release(*PANEL[name])
            wait(PANEL_MS)
        else:
            pending.append(f"{'+' if kind == 'on' else '-'}{value}")
            rig.send(kd.note_on(value, 100) if kind == "on" else kd.note_off(value))
    if ns.messages:
        ns.messages.write_text("\n".join(messages) + "\n", encoding="utf-8")
    return lines


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--set", nargs="*", help="patches, e.g. A.mode=2 (ns4_arp_modes fields)")
    ap.add_argument("--hold", type=int, choices=(0, 1), default=0, help="stored KB Hold")
    ap.add_argument(
        "--no-layer-hold", nargs="*", choices=("A", "B", "C"), help="layers KB Hold skips"
    )
    ap.add_argument("--script", required=True)
    ap.add_argument("--messages", type=Path, help="write every DSP message here (local only)")
    ap.add_argument("--tempo", type=float, default=300.0)
    ns = ap.parse_args(argv)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    print("\n".join(run(ns)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
