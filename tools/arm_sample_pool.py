#!/usr/bin/env python3
r"""Which sample voice the firmware takes: the SAMPLES layer pool and its steal order.

Evidence: `docs/research/synth-voice-pool.md` section 2.4. A factory `.ns4p` with a SAMPLES layer
is recalled by the host firmware, one factory sample is bound to every SAMPLES layer with the real
loader (`arm_dsp_capture.bind_samples`), keys go in as MIDI, and every write of the SY voice state
word `0x92414 + 0x38 k` is printed with its record `k`. No DSP runs, so nothing here depends on
what a voice sounds like.

    C=target/fw_unpacked
    uv run --with unicorn python tools/arm_sample_pool.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --set order \
        --program "factory_programs/Program/Bank D/Grand Strings.ns4p" \
        --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"

Needs `unicorn` and the unpacked v1.66 images; nothing vendor-derived is written.
"""

from __future__ import annotations

import argparse
from collections.abc import Iterable
from pathlib import Path

import arm_voice_mode as vm
import arm_voice_pool as vp

# VERIFIED (full machine run, research s2.2): state word of record `k` of the SY chip.
STATE_BASE, STATE_STRIDE = 0x92414, 0x38
RECORDS = 64
# VERIFIED (listing `0xC01E2708..0xC01E27BC`): after a voice start the firmware polls, up to
# 0x258 ticks, for the SY's release report (`[0xC05B044C + 4 chip] & mask`). No DSP runs here.
# ASSUMED: the SY reports at once, so the three `tst r2, r3` sites get r2 = all ones.
RELEASE_TEST_PCS = (0xC01E2708, 0xC01E2774, 0xC01E27BC)


def record_of(dm_word: int) -> int | None:
    """Record index of a voice state word, `None` for any other address."""
    k, rest = divmod(dm_word - STATE_BASE, STATE_STRIDE)
    return k if rest == 0 and 0 <= k < RECORDS else None


def state_writes(pairs: Iterable[tuple[str, int, int]]) -> list[tuple[int, int]]:
    """`(record, value)` for every `(chip, dm_word, word2)` that writes a voice state word."""
    out = []
    for chip, dm_word, value in pairs:
        k = record_of(dm_word)
        if chip == "SY" and k is not None:
            out.append((k, value))
    return out


def key_words(messages: Iterable[tuple[str, int, int, int]]) -> list[str]:
    """`PNO2.v0:0b/24/5a` per distinct `(chip, core, dm_word, word2)` key status word: the
    voices of the layers that do not play samples."""
    out = []
    for chip, core, dm_word, value in messages:
        word = vm.decode_key_word(dm_word, value)
        if word:
            out.append(f"{chip}{core}.{word.text()}")
    return list(dict.fromkeys(out))


def format_events(result: list[tuple[tuple, list[tuple[int, int]], list[str]]]) -> str:
    """One line per event: `on24 v0:1c0794 v0:1c07cd PNO2.v0:0b/24/5a`."""
    lines = []
    for event, writes, words in result:
        head = "".join(str(x) for x in event[:2])
        sample = [f"v{k}:{v:x}" for k, v in writes]
        lines.append(" ".join([head, *sample, *words]))
    return "\n".join(lines)


def _on(note: int, velocity: int = 90) -> tuple:
    return ("on", note, velocity)


def _off(note: int) -> tuple:
    return ("off", note)


def _fill(count: int, first: int = 24) -> list[tuple]:
    return [_on(first + n) for n in range(count)]


# 48 held keys 24..71 fill the pool; key `n` sits on record `n - 24`.
_FULL = 48
SEQUENCES = {
    "order": {
        "held": _fill(70),
        "restrike": [e for _ in range(4) for e in (_on(60), _off(60))],
    },
    "release": {
        "released-30": [*_fill(_FULL), _off(30), _on(90), _on(91), _on(92)],
        "released-40-30": [*_fill(_FULL), _off(40), _off(30), _on(90), _on(91), _on(92)],
        "released-30-40": [*_fill(_FULL), _off(30), _off(40), _on(90), _on(91), _on(92)],
        "descending": [*[_on(n) for n in range(71, 23, -1)], _on(90), _on(91), _on(92)],
        "restrike-oldest": [*_fill(_FULL), _off(24), _on(24), _on(90), _on(91)],
        "restrike-held": [*_fill(_FULL), _on(30), _on(90)],
        "velocity": [*[_on(24 + n, 127 - 2 * n) for n in range(_FULL)], _on(90), _on(91)],
    },
    "pedals": {
        "sustain": [("sus", 127), *_fill(_FULL), _off(40), _off(30), _on(90), _on(91), _on(92)],
        "sostenuto": [*_fill(_FULL), ("sos", 127), _off(30), _on(90), _on(91)],
    },
}


def install_release_ack(emu) -> None:  # noqa: ANN001  # pragma: no cover - firmware
    """Answer the SY release report the voice start waits for (`RELEASE_TEST_PCS`)."""

    def ack(_uc, _a, _s, _u) -> None:  # noqa: ANN001
        emu.set_reg(2, 0xFFFFFFFF)

    for pc in RELEASE_TEST_PCS:
        emu.uc.hook_add(emu._u.UC_HOOK_CODE, ack, begin=pc, end=pc)


def play(session, rig, sequence, ticks: int = 4):  # pragma: no cover - firmware
    """`(event, [(record, value)], key words)` per event, from the settled state."""
    import arm_sy_voice as sv

    emu = session.emu
    session.reset()
    result = []
    for event in sequence:
        emu.clear_messages()
        rig.send(vm.midi(event))
        messages = []
        for _ in range(ticks):
            messages += [m for _, m in rig.tick(1)]
            emu.clear_messages()
            sv.pump(emu)
            messages += emu.messages
            emu.clear_messages()
        writes = state_writes((m.chip, m.dm_word, m.word2) for m in messages)
        words = key_words((m.chip, m.core, m.dm_word, m.word2) for m in messages)
        result.append((event, writes, words))
    return result


def boot(ns: argparse.Namespace, program: bytes):  # pragma: no cover - firmware
    """`arm_voice_mode.boot` plus one factory sample on every SAMPLES layer."""
    import arm_dsp_capture as dc
    import arm_piano_load as pl

    session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), program)
    install_release_ack(session.emu)
    layers = dc.bind_samples(session.emu, pl.read_npno(ns.ns4b, ns.member, -1))
    print(f"sample layers bound: {layers}", flush=True)
    dc.run_phase(rig, 40, "bind")
    session.load_state(session.state_bytes())
    return session, rig


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--member", help="sample in the backup (default: the capture tool's)")
    ap.add_argument("--as-is", action="store_true", help="keep the program's layers and modes")
    ap.add_argument("--kb-hold", action="store_true", help="set the program's KB Hold first")
    ap.add_argument("--unison", type=int, choices=range(4), help="set layer A's Unison")
    ap.add_argument("--set", choices=sorted([*SEQUENCES, "kbhold", "layers"]), default="order")
    ns = ap.parse_args(argv)

    import arm_dsp_capture as dc  # pragma: no cover - firmware

    ns.member = ns.member or dc.SAMPLE_MEMBER  # pragma: no cover
    program = ns.program.read_bytes()  # pragma: no cover
    if not ns.as_is:  # pragma: no cover
        program = vm.patch_program(program, mono=0, legato=0, prio=0)
    if ns.unison is not None:  # pragma: no cover
        import sample_follow_check as sfc

        program = sfc.patch(program, unison=ns.unison)
    if ns.kb_hold:  # pragma: no cover
        import arm_pedal_cases as pc

        program = pc.hs.set_kb_hold(program, True)
    session, rig = boot(ns, program)  # pragma: no cover
    sets = {**SEQUENCES, "kbhold": vp.KB_HOLD_SEQUENCES, "layers": vp.LAYER_SEQUENCES}
    for name, sequence in sets[ns.set].items():  # pragma: no cover
        print(f"== {name}\n{format_events(play(session, rig, sequence))}", flush=True)
    return 0  # pragma: no cover


if __name__ == "__main__":
    raise SystemExit(main())
