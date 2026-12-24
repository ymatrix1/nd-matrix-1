#!/usr/bin/env python3
"""What the firmware sends for a Mono / Legato synth layer (note priority, mode words, key words).

Evidence: `docs/research/synth-voice-mode.md`. A factory `.ns4p` with the layer A voice bits
patched is recalled by the firmware itself (`arm_program_load.build_image`, real boot), then keys
are sent to the keybed UART and the PNO key status words (DM `0xC1DCC + voice`) are decoded.
`keys` presses and releases only; `pedal` adds the sustain (CC64) and sostenuto (CC66) pedals.

    C=target/fw_unpacked
    P="target/programs/Program/Bank A/Smooth Lead.ns4p"
    uv run --with unicorn python tools/arm_voice_mode.py keys $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program "$P"
    uv run --with unicorn python tools/arm_voice_mode.py pedal $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program "$P"
    uv run --with unicorn python tools/arm_voice_mode.py strip $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --cache target/keydown.snap
    python tools/arm_voice_mode.py patch "$P" target/patched.ns4p --legato 1 --glide 90

`patch` output feeds `make_program_eeprom.py` for the low-level (LLE) glide check. A boot takes
about 40 s per variant. Needs `unicorn` and the unpacked v1.66 images; nothing vendor-derived is
written outside the git-ignored paths the caller names.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path

# VERIFIED (run): layer A bit positions (first bit, width) in the `.ns4p` file, found by flipping
# each bit and reading `ns4 convert`; `tools/tests/test_arm_voice_mode.py` pins them.
FIELDS = {
    "legato": (3325, 1),
    "mono": (3326, 1),
    "prio": (3327, 2),
    "glide": (3329, 7),
}
# VERIFIED (run): PNO core 2 key status words, one per voice.
KEY_WORDS = range(0xC1DCC, 0xC1E00)
# VERIFIED (run): strip words of synth layer A: the legato flag and the two polyphony words.
LEGATO_WORD, POLY_WORDS = 0xE0024, (0xE0039, 0xE003A)
EDIT_VOICE_MODE = 0x101

# Key sequences, `(on|off, note[, velocity])`. Pressed order differs from pitch order on purpose.
SEQUENCES = {
    "stack": [
        ("on", 67, 100),
        ("on", 60, 80),
        ("on", 64, 60),
        ("off", 64),
        ("off", 60),
        ("off", 67),
    ],
    "stack-mid": [
        ("on", 67, 100),
        ("on", 60, 80),
        ("on", 64, 60),
        ("off", 60),
        ("off", 64),
        ("off", 67),
    ],
    "inside": [
        ("on", 64, 100),
        ("on", 72, 80),
        ("on", 55, 60),
        ("off", 55),
        ("off", 72),
        ("off", 64),
    ],
}

# Pedal events are `(sus|sos, value)` beside the keys: CC64 sustain (127 full, 64 half) and CC66.
PEDAL_CC = {"sus": 64, "sos": 66}


def _stacked(pedal: str, *lifts: int) -> list[tuple]:
    """67 then 60 held, 60 released under `pedal` positions `lifts`, the pedal up, 67 off."""
    first, *rest = lifts
    return [
        ("on", 67, 100),
        ("on", 60, 80),
        (pedal, first),
        ("off", 60),
        *[(pedal, value) for value in rest],
        (pedal, 0),
        ("off", 67),
    ]


PEDAL_SEQUENCES = {
    "full": _stacked("sus", 127),
    "half": _stacked("sus", 64),
    "full-half": _stacked("sus", 127, 64),
    "half-full": _stacked("sus", 64, 127),
    "sostenuto": _stacked("sos", 127),
    # Sostenuto holds 67; 60 sounds, released under the full pedal, which then lifts.
    "sostenuto-other": [
        ("on", 67, 100),
        ("sos", 127),
        ("off", 67),
        ("on", 60, 80),
        ("sus", 127),
        ("off", 60),
        ("sus", 0),
        ("sos", 0),
    ],
    # Sostenuto pressed on the full pedal latches it: the lift happens at its release.
    "latched": [
        ("on", 67, 100),
        ("on", 60, 80),
        ("sus", 127),
        ("sos", 127),
        ("off", 60),
        ("sus", 0),
        ("sos", 0),
        ("off", 67),
    ],
    # The same latch, the pedal leaving full for half before it lifts.
    "latched-half": [
        ("on", 67, 100),
        ("on", 60, 80),
        ("sus", 127),
        ("sos", 127),
        ("sus", 64),
        ("off", 60),
        ("sus", 0),
        ("sos", 0),
        ("off", 67),
    ],
    # A second key played and released while the pedal stays down, then 72 after the lift.
    "replay": [
        ("on", 67, 100),
        ("on", 60, 80),
        ("sus", 127),
        ("off", 60),
        ("on", 62, 70),
        ("off", 62),
        ("sus", 0),
        ("on", 72, 70),
        ("off", 72),
        ("off", 67),
    ],
    # A key the pedal holds still takes part in Low (60) and High (72) priority.
    "shadow-low": [("sus", 127), ("on", 60, 100), ("off", 60), ("on", 72, 80), ("sus", 0)],
    "shadow-high": [("sus", 127), ("on", 72, 100), ("off", 72), ("on", 60, 80), ("sus", 0)],
}


def arp_gate(program: bytes) -> bytes:
    """`program` with layer A's arpeggiator running in Gate mode on its own clock."""
    import arm_arp_flag_trace as ft

    return ft.apply_patches(program, ["A.run=1", "A.mode=2", "A.mst_clk=0"])


def midi(event: tuple) -> bytes:
    """The channel 1 bytes of a key or pedal event."""
    kind, a = event[0], event[1]
    if kind in PEDAL_CC:
        return bytes([0xB0, PEDAL_CC[kind], a])
    return bytes([0x90, a, event[2]]) if kind == "on" else bytes([0x80, a, 0])


@dataclass(frozen=True)
class KeyWord:
    """One key status word: `status << 24 | (note - 60) << 16 | velocity << 8 | code`."""

    voice: int
    status: int
    note: int
    velocity: int
    code: int

    def text(self) -> str:
        tail = f"/{self.code:02x}" if self.code else ""
        return f"v{self.voice}:{self.status:02x}/{self.note}/{self.velocity:02x}{tail}"


def decode_key_word(dm_word: int, word2: int) -> KeyWord | None:
    """The key word at `dm_word`, or `None` for any other DSP address."""
    if dm_word not in KEY_WORDS:
        return None
    key = (word2 >> 16) & 0xFF
    return KeyWord(
        voice=dm_word - KEY_WORDS.start,
        status=(word2 >> 24) & 0xFF,
        note=60 + (key - 256 if key > 127 else key),
        velocity=(word2 >> 8) & 0xFF,
        code=word2 & 0xFF,
    )


def patch_program(data: bytes, **fields: int) -> bytes:
    """`data` (a `.ns4p`) with the named layer A fields set, most significant bit first."""
    out = bytearray(data)
    for name, value in fields.items():
        start, width = FIELDS[name]
        if not 0 <= value < 1 << width:
            raise ValueError(f"{name}={value} does not fit {width} bits")
        for i in range(width):
            bit = start + i
            mask = 0x80 >> (bit % 8)
            if (value >> (width - 1 - i)) & 1:
                out[bit // 8] |= mask
            else:
                out[bit // 8] &= ~mask
    return bytes(out)


def boot(code: Path, sram: Path, eeprom: bytes, program: bytes):  # pragma: no cover - firmware
    """Full machine with `program` recalled from the EEPROM, settled and ready for keys."""
    import arm_dsp_capture as dc
    import arm_keydown as kd
    import arm_program_load as apl
    import arm_screens as sc
    import arm_voice_gate as vg

    session = sc.Session(code, sram)
    session.load_eeproms(apl.build_image(eeprom, program, "voice mode"))
    kd.install_board_present(session.emu)
    session.boot()
    rig = kd.Rig(session.emu, kd.Uart2().install(session.emu))
    session.emu.install_dsp_ports()
    dc.install_dsp_ack(session.emu)
    vg.install_spi_neutral(session.emu)
    dc.run_phase(rig, dc.LOAD_TICKS, "load")
    dc.run_phase(rig, dc.IDLE_TICKS, "idle")
    session.load_state(session.state_bytes())
    return session, rig


def play(session, rig, sequence, ticks: int = 8):  # pragma: no cover - firmware
    """`(event, key words)` per event, from the settled state."""
    import arm_sy_voice as sv

    emu = session.emu
    session.reset()
    result = []
    for event in sequence:
        emu.clear_messages()
        rig.send(midi(event))
        messages = []
        for _ in range(ticks):
            messages += [m for _, m in rig.tick(1)]
            emu.clear_messages()
            sv.pump(emu)
            messages += emu.messages
            emu.clear_messages()
        words = [decode_key_word(m.dm_word, m.word2) for m in messages]
        result.append((event, list(dict.fromkeys(w for w in words if w))))
    return result


def format_result(result) -> str:
    """One line per sequence: `on67@100[...]  off64[...]`."""
    out = []
    for event, words in result:
        head = f"{event[0]}{event[1]}" + (f"@{event[2]}" if len(event) > 2 else "")
        out.append(head + "[" + " ".join(w.text() for w in words) + "]")
    return "  ".join(out)


def strip_words(code: Path, sram: Path, cache: Path | None):  # pragma: no cover - firmware
    """`{mode: {dm_word: value}}` for the voice mode edit (0 poly, 1 mono, 2 legato)."""
    import arm_edit_capture as aec
    import arm_zone_capture as zc

    setup = zc.prepare(code, sram, cache)
    setup.keep({4})  # zone layer 4 = synth layer A
    setup.rig.tick(2)
    setup.freeze()
    base, out = setup.blob, {}
    for mode in (0, 1, 2):
        setup.blob = base
        setup.reset()
        # The value cell is Q16.16: a plain integer reads as poly.
        during, later, err = aec.apply_value(
            setup.emu, setup.stores[4].address, EDIT_VOICE_MODE, mode << 16, window=1_000_000
        )
        if err:
            raise SystemExit(err)
        messages = [m[1] if isinstance(m, tuple) else m for m in [*during, *later]]
        out[mode] = {
            m.dm_word: m.word2 for m in messages if m.dm_word in (LEGATO_WORD, *POLY_WORDS)
        }
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    for name in ("keys", "pedal", "strip"):
        p = sub.add_parser(name)
        p.add_argument("image", type=Path)
        p.add_argument("sram", type=Path)
    for name in ("keys", "pedal"):
        sub.choices[name].add_argument("--eeprom", type=Path, required=True)
        sub.choices[name].add_argument("--program", type=Path, required=True)
    sub.choices["pedal"].add_argument(
        "--arp-gate", action="store_true", help="run layer A's arpeggiator in Gate mode"
    )
    sub.choices["strip"].add_argument("--cache", type=Path)
    p = sub.add_parser("patch")
    p.add_argument("program", type=Path)
    p.add_argument("out", type=Path)
    for name in FIELDS:
        p.add_argument(f"--{name}", type=int)
    ns = ap.parse_args(argv)

    if ns.command == "patch":
        fields = {n: getattr(ns, n) for n in FIELDS if getattr(ns, n) is not None}
        ns.out.parent.mkdir(parents=True, exist_ok=True)
        ns.out.write_bytes(patch_program(ns.program.read_bytes(), **fields))
        print(f"{ns.out}: {fields}")
    elif ns.command == "strip":  # pragma: no cover - firmware
        for mode, words in strip_words(ns.image, ns.sram, ns.cache).items():
            print(f"mode {mode}: " + " ".join(f"{a:#x}={v:#010x}" for a, v in words.items()))
    else:  # pragma: no cover - firmware
        eeprom, program = ns.eeprom.read_bytes(), ns.program.read_bytes()
        sequences = PEDAL_SEQUENCES if ns.command == "pedal" else SEQUENCES
        if getattr(ns, "arp_gate", False):
            program = arp_gate(program)
        for mode, mono, legato in (("mono", 1, 0), ("legato", 0, 1)):
            for prio in (0, 1, 2):
                patched = patch_program(program, mono=mono, legato=legato, prio=prio)
                session, rig = boot(ns.image, ns.sram, eeprom, patched)
                for name, sequence in sequences.items():
                    line = format_result(play(session, rig, sequence))
                    print(f"{mode} prio{prio} {name}: {line}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
