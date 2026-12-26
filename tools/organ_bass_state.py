#!/usr/bin/env python3
"""Key-down state of the B3 Bass processor from the real ARM code: weight increments and `G`.

`docs/research/organ-farfisa-bass.md` s11. The key-down of `Edt_Org_kModel = 5` (drawbars
`888888888`, velocity 100, ascending keys 24..108, one emulator session) writes

* window 1 `DM 0x951F1 + k` and window 2 `DM 0x95241 + k` of the Bass processor, additively,
* the output gain word `DM 0xB44C9` (`G`), a soft clip `G = phi(S)` of the plain sum `S` of
  per-key steps (`phi` is piecewise linear, `PHI_KNOTS`).

    uv run --with unicorn --with capstone --with numpy python tools/organ_bass_state.py capture \
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
        target/bass-state.csv --cache target/settled.snap

The CSV is `key,window,index,delta_bits`: window 1 / 2 rows are the f32 increment of a word,
window 0 rows (index 0) are the step of `S`. `verify` replays the rule on a full capture.
The values are the firmware's tables in another encoding, so a full capture stays in `target/`;
the tracked `docs/research/data/bass-state.csv` is written with `--positions`
(`key,window,index`, D128).
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

W1_BASE, W2_BASE = 0x951F1, 0x95241
# VERIFIED: words each processor reads per window. Model 0 (B3, `0x121E2B`) takes two 40 pair dot
# products (`organ/b3_bass_fw/native/b3_head.rs`, `PAIRS`), model 5 (B3 Bass, `0x122296`) 28 and 34
# pairs (`proc_dot.rs`). A narrower capture drops the high partials of the upper keys.
WINDOW_WORDS = {0: (80, 80), 5: (56, 68)}
G_WORD = 0xB44C9
# VERIFIED: `(S, G, slope)` at the start of each segment of `phi` (ARM ascending run of keys
# 24..108, `docs/research/organ-keydown-gain.md`); `G` stops at 511/512.
PHI_KNOTS = (
    (0.0, 0.0, 1.0),
    (0.5, 0.5, 0.5),
    (1.0, 0.75, 0.25),
    (1.5, 0.875, 0.125),
    (2.25, 0.96875, 1 / 32),
    (2.75, 0.984375, 1 / 64),
    (3.5, 0.99609375, 1 / 128),
    (3.75, 0.998046875, 0.0),
)


def f32(bits: int) -> float:
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def f32_bits(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def phi(s: float) -> float:
    """`G` from the plain sum `S` (piecewise linear over `PHI_KNOTS`)."""
    s0, g0, slope = next((k for k in reversed(PHI_KNOTS) if s >= k[0]), PHI_KNOTS[0])
    return g0 + (s - s0) * slope


def phi_inv(g: float) -> float:
    """`S` from `G` (inverse of `phi`; the ceiling returns the first `S` that reaches it)."""
    if g >= PHI_KNOTS[-1][1]:
        return PHI_KNOTS[-1][0]
    s0, g0, slope = next((k for k in reversed(PHI_KNOTS[:-1]) if g >= k[1]), PHI_KNOTS[0])
    return s0 + (g - g0) / slope


def window_index(addr: int, model: int = 5) -> tuple[int, int] | None:
    """`(window, index)` of a weight word the processor of `model` reads, `None` otherwise."""
    w1_words, w2_words = WINDOW_WORDS[model]
    if W1_BASE <= addr < W1_BASE + w1_words:
        return 1, addr - W1_BASE
    if W2_BASE <= addr < W2_BASE + w2_words:
        return 2, addr - W2_BASE
    return None


def key_rows(
    key: int,
    words: list[tuple[int, int]],
    state: dict[tuple[int, int], float],
    g_prev: float,
    model: int = 5,
) -> tuple[list[tuple[int, int, int, float]], float, float]:
    """`(rows, step of S, new G)` of one key-down; `state` holds the word values before the key."""
    new: dict[tuple[int, int], float] = {}
    g = g_prev
    for addr, bits in words:
        pos = window_index(addr, model)
        if pos is not None:
            new[pos] = f32(bits)
        if addr == G_WORD:
            g = f32(bits)
    rows = []
    for pos, value in sorted(new.items()):
        rows.append((key, pos[0], pos[1], value - state.get(pos, 0.0)))
        state[pos] = value
    step = phi_inv(g) - (phi_inv(g_prev) if g_prev > 0 else 0.0)
    return rows, step, g


def csv_lines(rows: list[tuple[int, int, int, float]], steps: dict[int, float]) -> list[str]:
    out = ["key,window,index,delta_bits"]
    out += [f"{k},{w},{i},{f32_bits(d):#010x}" for k, w, i, d in rows]
    out += [f"{k},0,0,{f32_bits(s):#010x}" for k, s in sorted(steps.items())]
    return out


def positions(lines: list[str]) -> list[str]:
    """The window 1 and 2 rows of `csv_lines` without their values."""
    rows = [line.split(",")[:3] for line in lines[1:]]
    return ["key,window,index"] + [",".join(r) for r in rows if r[1] != "0"]


def set_harmonic(emu, store) -> None:  # noqa: ANN001  # pragma: no cover - needs the ARM harness
    """Select the 3rd harmonic percussion (edit `0x177` = 1); the key-down then writes its table."""
    import arm_edit_capture as aec
    from arm_organ_perc import PERC_IDS

    aec.apply_value(emu, store.address, PERC_IDS["harmonic"], 1, window=400_000)


def cmd_capture(a: argparse.Namespace) -> int:  # pragma: no cover - needs the ARM harness
    import arm_edit_capture as aec
    import arm_model_paths as mp
    import arm_steady as ast
    import organ_b3_pass as ob

    emu, _ = aec.settled_emulator(a.code, a.sram, a.cache)
    mp.ensure_scratch(emu)
    store = next(s for s in aec.first_store_per_layer(aec.find_stores(emu)) if s.kind == "organ")
    mp.install_model(emu, store, a.model)
    if a.harmonic:
        set_harmonic(emu, store)
    rec = emu.read32(ob.RECORD_TABLE)
    for k, v in enumerate(int(c) for c in a.drawbars):
        emu.write32(rec + ob.DRAWBAR_WORDS + 4 * k, v)
    emu.uc.mem_write(rec + ob.DIRTY, bytes([1]))
    emu.uc.mem_write(rec + ob.BUSY, bytes([1]))
    ast.call_preserving(emu, ob.RECORD_UPDATE, rec, max_insns=20_000_000)
    state: dict[tuple[int, int], float] = {}
    rows: list[tuple[int, int, int, float]] = []
    steps: dict[int, float] = {}
    g = 0.0
    for key in range(a.first, a.last + 1):
        words = []
        for off in (ob.SUB_DRAWBARS, ob.SUB_PERCUSSION):
            emu.clear_messages()
            args = ob.keydown_args(a.model, off == ob.SUB_PERCUSSION)
            ast.call_preserving(
                emu, ob.ITEM_KEYDOWN, emu.read32(rec + off), key, *args, max_insns=20_000_000
            )
            words += [
                (int(m.to_dict()["dm"], 16), int(m.to_dict()["w2"], 16))
                for m in emu.messages
                if m.to_dict()["chip"] == "PNO"
            ]
        r, steps[key], g = key_rows(key, words, state, g, a.model)
        rows += r
    lines = csv_lines(rows, steps)
    if a.positions:
        lines = positions(lines)
    a.csv.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(rows)} word increments, final G {g:.6f}")
    return 0


def cmd_verify(a: argparse.Namespace) -> int:
    header, *body = a.csv.read_text().splitlines()
    if header != "key,window,index,delta_bits":
        raise SystemExit(f"{a.csv}: no steps here, `verify` needs a capture without --positions")
    steps = {}
    for line in body:
        key, win, _idx, bits = line.split(",")
        if win == "0":
            steps[int(key)] = f32(int(bits, 16))
    for seq in ([60], [60, 64, 67], [67, 64, 60], list(range(24, 109))):
        print(seq[:3], f"G = {phi(sum(steps[k] for k in seq)):.6f}")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("capture")
    c.add_argument("code", type=Path)
    c.add_argument("sram", type=Path)
    c.add_argument("csv", type=Path)
    c.add_argument("--drawbars", default="888888888")
    c.add_argument("--model", type=int, choices=sorted(WINDOW_WORDS), default=5)
    c.add_argument("--harmonic", type=int, choices=(0, 1), default=0, help="1: percussion 3rd")
    c.add_argument("--first", type=int, default=24)
    c.add_argument("--last", type=int, default=108)
    c.add_argument("--cache", type=Path)
    c.add_argument("--positions", action="store_true", help="window positions only, no values")
    v = sub.add_parser("verify")
    v.add_argument("csv", type=Path)
    ns = ap.parse_args(argv)
    return cmd_capture(ns) if ns.cmd == "capture" else cmd_verify(ns)


if __name__ == "__main__":
    sys.exit(main())
