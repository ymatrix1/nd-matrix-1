#!/usr/bin/env python3
"""Which synth voice the firmware takes: the shared pool of layers A, B, C and the steal order.

Evidence: `docs/research/synth-voice-pool.md`. A factory `.ns4p` is recalled by the firmware and
keys are sent as in `arm_voice_mode.py`; each PNO key status word is printed with the DSP it went
to, so the 16 voices of one DSP stay apart from the next. `poly` (default) forces layer A to Poly
and runs the order sequences; `--as-is` keeps the program's layers and holds 30 keys.

    C=target/fw_unpacked
    uv run --with unicorn python tools/arm_voice_pool.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/Smooth Lead.ns4p"

The default run also compares the number of voices the held sequence takes with
`SYNTH_POOL_VOICES` of `synth/voice_pool.rs` and exits 1 when they differ.

Needs `unicorn` and the unpacked v1.66 images; nothing vendor-derived is written.
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path

import arm_voice_mode as vm

RUST_POOL = Path(__file__).resolve().parents[1] / "crates/nord-core/src/synth/voice_pool.rs"


def _on(note: int) -> tuple:
    return ("on", note, 90)


def _off(note: int) -> tuple:
    return ("off", note)


_FULL = [_on(n) for n in range(24, 72)]

SEQUENCES = {
    # 56 held keys: where each goes and which is cut first.
    "held": [_on(n) for n in range(24, 80)],
    # 90 takes the voice of 30, then 90 and 40 are released in both orders.
    "released-90-40": [*_FULL, _off(30), _on(90), _off(90), _off(40), _on(91), _on(92)],
    "released-40-90": [*_FULL, _off(30), _on(90), _off(40), _off(90), _on(91), _on(92)],
    # The oldest note is the highest.
    "descending": [_on(n) for n in range(71, 23, -1)] + [_on(90), _on(91)],
    # 25 is struck again, so its voice is no longer the oldest.
    "oldest": [*_FULL, _off(25), _on(100), _on(91), _on(92), _on(93)],
    "restrike": [e for _ in range(20) for e in (_on(60), _off(60))],
}


def _pedal(name: str, value: int) -> tuple:
    return (name, value)


# Which voice goes when a pedal, not the key, keeps a note sounding.
PEDAL_SEQUENCES = {
    "sustain": [_pedal("sus", 127), *_FULL, _off(30), _on(90), _on(91)],
    "sustain-lifted": [_pedal("sus", 127), *_FULL, _off(30), _pedal("sus", 0), _on(90), _on(91)],
    "sustain-two": [_pedal("sus", 127), *_FULL, _off(40), _off(30), _on(90), _on(91)],
    # 30 is struck again while the pedal holds its first voice (47 keys, so the strike fits).
    "sustain-restrike": [_pedal("sus", 127), *_FULL[:47], _off(30), _on(30), _on(90)],
    "sostenuto": [*_FULL, _pedal("sos", 127), _off(30), _on(90), _on(91)],
}
# `--kb-hold`: the program's KB Hold switch is set first.
KB_HOLD_SEQUENCES = {"kbhold": [*_FULL, _off(30), _on(90), _on(91)]}
LAYER_SEQUENCES = {"layers": [_on(n) for n in range(36, 66)]}


def format_events(result) -> str:
    """`on24[PNO2.v0:0b/24/5a]`, one token per event, the DSP before the voice."""
    out = []
    for event, words in result:
        text = " ".join(f"{dsp}.{word.text()}" for dsp, word in words)
        out.append(f"{event[0]}{event[1]}[{text}]")
    return "  ".join(out)


def voices_taken(result) -> int:
    """How many different `(dsp, voice)` pairs the key words of `result` name."""
    return len({(dsp, word.voice) for _, words in result for dsp, word in words})


def rust_pool_size(source: str) -> int:
    """`SYNTH_POOL_VOICES` of the Rust source."""
    return int(re.search(r"const SYNTH_POOL_VOICES: usize = (\d+);", source).group(1))


def play(session, rig, sequence, ticks: int = 4):  # pragma: no cover - firmware
    """`(event, [(dsp, key word)])` per event, from the settled state."""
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
        words = []
        for m in messages:
            word = vm.decode_key_word(m.dm_word, m.word2)
            if word:
                words.append((f"{m.chip}{m.core}", word))
        result.append((event, list(dict.fromkeys(words))))
    return result


def sequences(ns: argparse.Namespace) -> dict:
    """The sequence set the command line asks for."""
    if ns.pedals:
        return PEDAL_SEQUENCES
    if ns.kb_hold:
        return KB_HOLD_SEQUENCES
    return LAYER_SEQUENCES if ns.as_is else SEQUENCES


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--program", type=Path, required=True)
    ap.add_argument("--as-is", action="store_true", help="keep the program's layers and modes")
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--pedals", action="store_true", help="run the sustain and sostenuto cases")
    group.add_argument("--kb-hold", action="store_true", help="run the KB Hold case")
    ns = ap.parse_args(argv)

    program = ns.program.read_bytes()  # pragma: no cover - firmware
    if not ns.as_is:  # pragma: no cover - firmware
        program = vm.patch_program(program, mono=0, legato=0, prio=0)
    if ns.kb_hold:  # pragma: no cover - firmware
        import arm_pedal_cases as pc

        program = pc.hs.set_kb_hold(program, True)
    session, rig = vm.boot(ns.image, ns.sram, ns.eeprom.read_bytes(), program)  # pragma: no cover
    status = 0  # pragma: no cover
    for name, sequence in sequences(ns).items():  # pragma: no cover
        result = play(session, rig, sequence)
        print(f"{name}: {format_events(result)}", flush=True)
        if name == "held":
            want = rust_pool_size(RUST_POOL.read_text(encoding="utf-8"))
            taken = voices_taken(result)
            print(f"held: {taken} voices, SYNTH_POOL_VOICES {want}", flush=True)
            status = int(taken != want)
    return status  # pragma: no cover


if __name__ == "__main__":
    raise SystemExit(main())
