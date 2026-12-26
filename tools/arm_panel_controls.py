#!/usr/bin/env python3
"""The panel pots and LEDs of the host firmware: which input is which control (local only).

`check` moves every analog input of the booted firmware and reads back the id of the event it
posts, the title of the popup it opens and, for the drawbars, the LED bar it drives; it also
checks the LED polarity on the effect switches. Needs the state of `arm_screens.py boot`.

    uv run --with unicorn python tools/arm_screens.py boot target/fw_unpacked/bank0_CODE.bin \
        target/fw_unpacked/bank0_SRAM.bin --out target/oled/state.bin
    uv run --with unicorn python tools/arm_panel_controls.py check \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin

OS v1.66 only. Evidence: `docs/research/panel-analog-inputs.md` section 7.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

# VERIFIED (run, `check`): sample buffer of the analog inputs, byte `group * 8 + channel`, and the
# number of pots in groups 1 to 7.
BUFFER = 0x8000F800
POTS_PER_GROUP = (6, 8, 2, 6, 6, 7, 8)
# VERIFIED (run): tag of the event a pot posts; its id is the logical input.
TAG_POT = 0xC053F9C8
# VERIFIED (disassembly of the SRAM scan `0x800015A8`, run): LED buffer of ports `0x60000010`,
# `14`, `20`, `24`; 8 rows of one word each, a 0 bit is a lit LED.
LED_BUFFERS = (0x8000C0C0, 0x8000C0E0, 0x8000C100, 0x8000C120)
PORT_COLUMNS = (32, 8, 32, 8)
# VERIFIED (run): first LED of the 8 LED bar of drawbars 1 to 9 (also word `+4` of their rows in
# the service image's control table).
DRAWBAR_LEDS = (0xE0, 0x08, 0x28, 0x48, 0x68, 0x88, 0xA8, 0xC8, 0xE8)
FIRST_DRAWBAR = 6
# VERIFIED (run): popup title of each pot that opens one.
POPUPS = {
    1: "Rotary Drive",
    2: "Level Organ A",
    3: "Level Organ B",
    4: "Level Piano A",
    5: "Level Piano B",
    16: "Level Synth A",
    17: "Level Synth B",
    18: "Level Synth C",
    19: "Oscillator Ctrl",
    20: "LFO Rate",
    21: "Oscillator Env Amount",
    22: "Arpeggiator Rate",
    23: "Glide Rate",
    24: "Filter Frequency",
    25: "Filter Env Amount",
    26: "Filter Resonance",
    27: "LFO Amount",
    28: "Mod 2 Amount",
    29: "Mod 1 Rate",
    30: "Amp Drive",
    31: "Mod 1 Amount",
    32: "EQ Mid Freq",
    33: "Arpeggiator Range",
    34: "Mod 2 Rate",
    35: "EQ Treble",
    36: "EQ Bass",
    37: "EQ Middle",
    38: "Delay Tempo",
    39: "Delay Mix",
    40: "Reverb Amount",
    41: "Compressor Amount",
    42: "Delay Feedback",
}
# VERIFIED (run): matrix keys `(strobe, port, bit)` that switch the organ and the synth on.
ORGAN_ON, SYNTH_ON = (2, 0, 2), (1, 1, 6)
# VERIFIED (run): matrix keys whose popup reads `On`: delay, reverb, mod 2, mod 1, compressor.
EFFECT_KEYS = ((1, 1, 3), (1, 1, 5), (2, 1, 1), (4, 1, 4), (2, 1, 5))


def sample_address(pot: int) -> int:
    """Address of the sample byte of logical input `pot`."""
    if not 0 <= pot < sum(POTS_PER_GROUP):
        raise ValueError(f"no pot {pot}")
    for group, count in enumerate(POTS_PER_GROUP, start=1):
        if pot < count:
            break
        pot -= count
    return BUFFER + group * 8 + pot


def lit_leds(buffers: list[bytes]) -> set[int]:
    """Lit LEDs (`port << 8 | row << 5 | column`) of the four 32 byte LED buffers."""
    out = set()
    for port, (data, columns) in enumerate(zip(buffers, PORT_COLUMNS, strict=True)):
        for row, word in enumerate(struct.unpack("<8I", data)):
            out.update(port << 8 | row << 5 | c for c in range(columns) if not word >> c & 1)
    return out


def drawbar_sample(position: int) -> int:
    """Sample byte of drawbar position `position` (0 to 8): the input runs backwards."""
    return (int((1 - position / 8) * 65535 + 0.5)) >> 8


def bar_length(lit: set[int], drawbar: int) -> int:
    """Lit LEDs of the bar of drawbar `drawbar` (0 to 8)."""
    return sum(DRAWBAR_LEDS[drawbar] + i in lit for i in range(8))


def check(code: Path, sram: Path, state: Path) -> int:  # pragma: no cover - needs firmware
    import arm_analog_laws as laws
    import arm_events as ev
    import arm_screens as sc

    laws.require_v166(code.stat().st_size)
    s = sc.Session(code, sram)
    s.load_state(state.read_bytes())
    emu = s.emu
    ids: list[int] = []

    def on_dispatch(_uc, _addr, _size, _user) -> None:  # noqa: ANN001
        entry = emu.read32(emu.reg(13) + 4)
        if emu.read32(entry) == TAG_POT:
            ids.append(emu.read32(entry + 8))

    emu.uc.hook_add(emu._u.UC_HOOK_CODE, on_dispatch, begin=ev.DISPATCH_CALL, end=ev.DISPATCH_CALL)

    def start(*keys: tuple[int, int, int]) -> None:
        s.reset()
        for key in keys:
            s.press([key], hold=100, after=300, before=5)

    def put(pot: int, raw: int) -> None:
        emu.write_bytes(sample_address(pot), bytes([raw]))
        s.run(120)

    def leds() -> set[int]:
        return lit_leds([bytes(emu.read_bytes(a, 32)) for a in LED_BUFFERS])

    bad = 0
    for pot in range(sum(POTS_PER_GROUP)):
        start(ORGAN_ON, SYNTH_ON)
        ids.clear()
        texts = len(s.texts)
        for raw in (40, 210, 120):
            put(pot, raw)
        seen = [str(t) for t in s.texts[texts:]]
        title = POPUPS.get(pot)
        ok = bool(ids) and set(ids) == {pot} and (title is None or any(title in t for t in seen))
        bad += not ok
        print(f"pot {pot:2d}: event ids {sorted(set(ids))} popup {title} {'ok' if ok else 'FAIL'}")
    start(ORGAN_ON)
    for drawbar in range(9):
        got = []
        for position in range(9):
            put(FIRST_DRAWBAR + drawbar, drawbar_sample(position))
            got.append(bar_length(leds(), drawbar))
        ok = got == list(range(9))
        bad += not ok
        print(f"drawbar {drawbar + 1}: LEDs {got} {'ok' if ok else 'FAIL'}")
    for key in EFFECT_KEYS:
        start()
        s.run(100)
        before = leds()
        s.press([key], hold=100, after=300, before=5)
        on, off = leds() - before, before - leds()
        ok = bool(on) and not off
        bad += not ok
        print(f"key {key}: lit {sorted(map(hex, on))} {'ok' if ok else 'FAIL'}")
    print("check:", "all ok" if not bad else f"{bad} failed")
    return int(bool(bad))


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs firmware
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cmd", choices=["check"])
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--state", type=Path, default=Path("target/oled/state.bin"))
    ns = ap.parse_args(argv)
    return check(ns.image, ns.sram, ns.state)


if __name__ == "__main__":
    sys.exit(main())
