#!/usr/bin/env python3
"""ARM oracle for the piano timbre gain: play notes in the real firmware with a timbre mode forced.

The `kEq` handler stores the mode at `[[core + 0x390] + 0x5C]` and sends a sample reload trigger;
the
voice-frame builder `0xC00AA520` reads the mode of a **new** voice from `[[core + 0x390] + 0x58]`
(`docs/research/piano-timbre-gain.md` s3). The harness has no completed reload, so it writes `+0x58`
directly, sends a MIDI note-on over UART2 and records the gain word the ARM sends for the voice: the
first message to DM word `0x9252D` (float `amp / 2^23`; `0.25` = `0x3E800000` with no timbre).

    uv run --with unicorn --with capstone python tools/arm_piano_timbre.py capture \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache
        target/keydown.snap \
        --ns4b "<backup>.ns4b" --npno "Piano/Clavinet/Clavinet D6  6.1.npno" --out cases.json

Each case holds `mode`, `key`, `velocity`, `r8` (the internal velocity, argument 3 of
`0xC00AA520`) and
the `word`. `tools/piano_timbre_gain.py check` compares the model with them.

`filter` (same arguments, no `--out`) checks the filters of the Clav modes and of the modes
`0x10..=0x1A`: it calls the request routine `0xC00B29E8` for each mode and each layer and
compares the filter words sent to the sample DSP (both copies of the eleven sections) with the
ROM row at `0xC02AE850`
(`crates/nord-core/src/piano/timbre_filter/`, `docs/research/piano-timbre-gain.md` s7).


`messages` (with `--mode M --out FILE [--tick T]`) writes the layer 0 words the request routine
sends for mode `M` as `NS4_LLE_DSP_MESSAGES` lines, so the LLE's accelerator can be fed a mode
its ARM does not pick (`docs/research/smp-iir-accelerator.md`).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

GAIN_WORD1 = 0x9252D
FRAME_BUILDER = 0xC00AA520
KEQ_RETARGET = 0xC00C07D8
EDIT_KEQ = 0x15C
MODES = tuple(range(0x10, 0x1B))
KEYS = (24, 60, 96)
VELOCITIES = (30, 80, 127)
# ARM register ids of unicorn (`UC_ARM_REG_R0`, `R2`, `R3`, `SP`).
REG_R0, REG_R2, REG_R3, REG_SP = 66, 68, 69, 12
FILTER_REQUEST = 0xC00B29E8
FILTER_ROM = 0xC02AE850
ARM_BASE = 0xC0000000
CLAV_MODES = (0x0, 0x1, 0x4, 0x5, 0x8, 0x9, 0xC, 0xF)
# Every mode with a filter row: the Clav values, then the generic and Electric modes.
FILTER_MODES = CLAV_MODES + MODES
# The stored mode per `kEq` 0..7 when the handler does not see a file class (the generic path).
GENERIC_MODES = (0, 0x10, 0x11, 0x12) * 2
# Offset of the stored mode in the sound settings object `[[core + 0x390]]`.
STORED_MODE = 0x5C
SECTIONS, COEFFS, SECTION_WORDS = 11, 5, 7
# Sample DSP words of layer 0: left copy, the distance to the right copy and to the next layer.
FILTER_BASE, COPY_STRIDE, LAYER_STRIDE = 0xB2073, 0x54, 0xA8


def gain_word(words: list[tuple[int, int]]) -> int | None:
    """Value of the first message to the voice gain word, or None when no voice started."""
    for word1, word2 in words:
        if word1 == GAIN_WORD1:
            return word2
    return None


def case_rows(mode: int, key: int, velocity: int, r8: int, word: int) -> dict:
    """One JSON case."""
    return {"mode": mode, "key": key, "velocity": velocity, "r8": r8, "word": word}


def rom_row(code: bytes, mode: int) -> list[int]:
    """The 55 filter words of `mode` in an unpacked `bank0_CODE`."""
    at = FILTER_ROM - ARM_BASE + mode * SECTIONS * COEFFS * 4
    return [int.from_bytes(code[at + 4 * i : at + 4 * i + 4], "little") for i in range(55)]


def sent_row(words: list[tuple[int, int]], layer: int, copy: int) -> list[int | None]:
    """The words sent for sections 1..11 (section 0 is the fixed head) of one layer and copy."""
    last = dict(words)
    base = FILTER_BASE + layer * LAYER_STRIDE + copy * COPY_STRIDE
    return [
        last.get(base + SECTION_WORDS * section + k)
        for section in range(1, SECTIONS + 1)
        for k in range(COEFFS)
    ]


def head_words(words: list[tuple[int, int]], layer: int) -> list[int | None]:
    """The five coefficients sent for section 0 (left copy) of one layer."""
    last = dict(words)
    return [last.get(FILTER_BASE + layer * LAYER_STRIDE + k) for k in range(COEFFS)]


def message_lines(words: list[tuple[int, int]], tick: int, path: int = 1, comm: int = 4) -> str:
    """`TICK:PATH:COMM:WORD:VALUE` lines of the sample DSP writes (`NS4_LLE_DSP_MESSAGES`)."""
    return "".join(f"{tick}:{path}:{comm}:{a:#x}:{v:#010x}\n" for a, v in words)


def mismatches(code: bytes, mode: int, layer: int, words: list[tuple[int, int]]) -> int:
    """Number of sent filter words (both copies) that differ from the ROM row."""
    row = rom_row(code, mode)
    return sum(
        got != want
        for copy in (0, 1)
        for got, want in zip(sent_row(words, layer, copy), row, strict=True)
    )


def generic_modes(stored: list[int]) -> bool:
    """The stored modes of `kEq` 0..7 are the generic path's."""
    return tuple(stored) == GENERIC_MODES


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - drives the firmware
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_piano_load as pl
    import arm_steady as ast
    from unicorn import UC_HOOK_CODE

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("command", choices=["capture", "filter", "messages", "modes"])
    ap.add_argument("image", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--npno", required=True)
    ap.add_argument("--out", type=Path)
    ap.add_argument("--mode", type=lambda v: int(v, 0), help="timbre mode of `messages`")
    ap.add_argument("--tick", type=int, default=800, help="ARM tick of `messages`")
    ns = ap.parse_args(argv)
    if ns.command == "capture" and ns.out is None:
        ap.error("capture needs --out")
    if ns.command == "messages" and (ns.out is None or ns.mode is None):
        ap.error("messages needs --mode and --out")
    rig = kd.build_rig(ns.image, ns.sram, ns.cache)
    emu = rig.emu
    stub = pl.LibraryStub(
        {1: pl.device_image(pl.read_npno(ns.ns4b, ns.npno), "Library.npno")}, pl.KIND_FULL
    )
    stub.install(emu)
    pl.load_sound(emu, pl.managers(emu)[0], 1)
    pl.select_sound(emu, 1)
    pl.install_dsp_ready(emu)
    # core objects in the order the retarget visits them: the layer order
    objs: dict[int, None] = {}

    def on_retarget(uc, _a, _s, _u) -> None:  # noqa: ANN001
        objs[emu.read32(emu.read32(uc.reg_read(REG_R0) + 0xC) + 0x390)] = None

    handle = emu.uc.hook_add(UC_HOOK_CODE, on_retarget, begin=KEQ_RETARGET, end=KEQ_RETARGET + 4)
    for store in (s for s in ec.find_stores(emu) if s.kind == "piano"):
        ec.apply_value(emu, store.address, EDIT_KEQ, 1, window=1000)
    emu.uc.hook_del(handle)
    rig.tick(2 if ns.command == "capture" else 40)
    blob = ast.snapshot(emu)
    if ns.command == "messages":
        obj = sorted(objs)[0]
        request = emu.read32(obj + 0x48)
        emu.write32(request + 4, ns.mode)
        emu.write32(request + 8, 0)
        emu.clear_messages()
        emu.call(FILTER_REQUEST, request)
        words = [(m.word1, m.word2) for m in emu.messages]
        ns.out.write_text(message_lines(words, ns.tick), encoding="utf-8")
        print(f"mode {ns.mode:#x}: {len(words)} messages")
        return 0
    if ns.command == "modes":
        store = next(s for s in ec.find_stores(emu) if s.kind == "piano")
        stored = []
        for value in range(8):
            ast.restore(emu, blob)
            emu.install_dsp_ports()
            ast.enable_real_timer(emu)
            ec.apply_value(emu, store.address, EDIT_KEQ, value, window=1000)
            stored.append(emu.read32(emu.read32(pl.CORE0 + 0x390) + STORED_MODE))
        print(f"kEq 0..7 stored modes {[hex(m) for m in stored]}")
        return 0 if generic_modes(stored) else 1
    if ns.command == "filter":
        code = ns.image.read_bytes()
        bad = 0
        heads = set()
        for mode in FILTER_MODES:
            for layer, obj in enumerate(sorted(objs)):
                ast.restore(emu, blob)
                request = emu.read32(obj + 0x48)
                emu.write32(request + 4, mode)
                emu.write32(request + 8, 0)
                emu.clear_messages()
                emu.call(FILTER_REQUEST, request)
                words = [(m.word1, m.word2) for m in emu.messages]
                diff = mismatches(code, mode, layer, words)
                bad += diff
                heads.add(tuple(head_words(words, layer)))
                print(f"mode {mode:#x} layer {layer}: {len(words)} messages, {diff} of 110 differ")
        print(f"section 0 words over all runs: {sorted(heads, key=str)}")
        return 1 if bad or not objs else 0
    frames: list[tuple[int, int]] = []

    def on_frame(uc, _a, _s, _u) -> None:  # noqa: ANN001
        if not frames:
            frames.append((uc.reg_read(REG_R2), uc.reg_read(REG_R3)))

    emu.uc.hook_add(UC_HOOK_CODE, on_frame, begin=FRAME_BUILDER, end=FRAME_BUILDER + 4)
    cases = []
    for mode in (0, *MODES):
        for key in KEYS:
            for velocity in VELOCITIES:
                ast.restore(emu, blob)
                frames.clear()
                for obj in objs:
                    emu.write32(obj + 0x58, mode)
                rig.send(kd.note_on(key, velocity))
                words = [(m.word1, m.word2) for _, m in rig.tick(30)]
                word = gain_word(words)
                if word is None or not frames:
                    continue
                cases.append(case_rows(mode, key, velocity, frames[0][1], word))
                print(cases[-1], flush=True)
    ns.out.write_text(json.dumps({"cases": cases}, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
