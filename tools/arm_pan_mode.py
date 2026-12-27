#!/usr/bin/env python3
"""The pan mode of the Synth level faders of the booted ARM (OS v1.66).

Boots the firmware with the panel models and checks that the panel key `PAN_KEY` turns the Synth
level faders into layer pan pots: the popup reads `Pan Synth A` with `pan / 6`, the DSP gets the
pan gain words of `synth/layer_pan.rs`, and the Organ and Piano faders stop showing one.
Only numbers are printed. Needs the state of `arm_screens.py boot`.

    uv run --with unicorn python tools/arm_screens.py boot CODE SRAM --out target/oled/state.bin
    uv run --with unicorn python tools/arm_pan_mode.py CODE SRAM

See `docs/research/undocumented-panel-functions.md`.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

MODIFIER_WORD = 0xC05846AC  # bit 0 set: Shift is up (arm-oled-render.md s17.3)
PAN_KEY = (0x04, 1, 6)  # key id 70; the printed button is not identified
SYNTH_ON, ORGAN_ON = (1, 1, 6), (2, 0, 2)
ORGAN_A, PIANO_A, SYNTH_A = 2, 4, 16  # analog inputs of the level faders
# DSP words of the left and right pan gain of Synth A (synth-knob-laws.md)
PAN_WORDS = (0xC1390, 0xC1391)
PAN_MAX = 60
# (fader sample, expected popup value)
CASES = ((0, "-10.0"), (127, "+0.0"), (255, "+10.0"))


def pan_of(text: str) -> float:
    """The stored pan of a popup value (`"-10.0"` is -60)."""
    return float(text) * PAN_MAX / 10


def gains(pan: float) -> tuple[float, float]:
    """Left and right gain at `pan` (-60 to 60), the law of `synth/layer_pan.rs`."""
    x = pan / PAN_MAX
    return (1 - x) * (1 + x / 3), (1 + x) * (1 - x / 3)


def f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def run(ns) -> int:  # pragma: no cover - needs the booted firmware
    import arm_emu as ae
    import arm_panel_controls as pc
    import arm_screens as sc

    s = sc.Session(ns.code, ns.sram)
    s.load_state(ns.state.read_bytes())
    emu = s.emu

    def press(key, shift_up: bool = True) -> None:  # noqa: ANN001
        if shift_up:  # after a restore the word reads "Shift held"
            emu.write32(MODIFIER_WORD, 1)
        s.press([key], hold=60, after=200, before=5)
        emu.install_dsp_ports()  # the firmware rewrites its port objects after a key

    def move(pot: int, raw: int) -> tuple[list[str], list]:
        texts, writes = len(s.texts), len(emu.port_writes)
        emu.write_bytes(pc.sample_address(pot), bytes([raw]))
        s.run(200)
        sent = ae.group_port_writes(emu.port_writes[writes:], emu.pad)
        return [t.text for t in s.texts[texts:]], sent

    failed = 0

    def check(name: str, ok: bool) -> None:
        nonlocal failed
        failed += not ok
        print(f"{name}: {'ok' if ok else 'FAIL'}")

    for key in (SYNTH_ON, ORGAN_ON):
        press(key, shift_up=False)  # the section keys as arm_panel_controls.py presses them
    move(SYNTH_A, 40)
    texts, sent = move(SYNTH_A, 180)
    check("before the key the fader is a level", not any(m.dm_word in PAN_WORDS for m in sent))
    for name, pot in (("Piano", PIANO_A), ("Organ", ORGAN_A)):
        texts = move(pot, 40)[0] + move(pot, 200)[0]
        check(f"before the key the {name} fader shows a level", f"Level {name} A" in texts)

    press(PAN_KEY)
    for raw, shown in CASES:
        texts, sent = move(SYNTH_A, raw)
        got = {m.dm_word: f32(m.word2) for m in sent if m.dm_word in PAN_WORDS}
        want = gains(pan_of(shown))
        ok = shown in texts and len(got) == 2
        ok = ok and all(abs(got[w] - g) < 1e-6 for w, g in zip(PAN_WORDS, want, strict=True))
        check(f"pan {shown}: gains {[round(got.get(w, -1), 4) for w in PAN_WORDS]}", ok)
    move(SYNTH_A, 40)
    check("the mode stays after the key is up", any(t.startswith("-") for t in move(SYNTH_A, 0)[0]))
    for name, pot in (("Organ", ORGAN_A), ("Piano", PIANO_A)):
        first, second = move(pot, 40), move(pot, 220)
        texts, sent = first[0] + second[0], first[1] + second[1]
        silent = not texts and not any(m.dm_word in PAN_WORDS for m in sent)
        check(f"in pan mode the {name} fader shows and pans nothing", silent)
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--state", type=Path, default=Path("target/oled/state.bin"))
    return run(ap.parse_args(argv))


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
