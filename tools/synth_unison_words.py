#!/usr/bin/env python3
"""The oscillator P words of every wave type under `kOscUnison` 0..3 (bean `ns4-om1b`).

`synth_p_writer.py` set the pending words `[strip + 0x9C]` (`a`) and `[strip + 0xA0]` (`b`) by hand,
one at a time. This probe runs the firmware's own `Edt_Syn_kOscUnison` handler (edit id `0x12C`)
for each knob value, reads the pending words it leaves, then calls the apply function for every
wave type and compares the slot's words with what the engine port composes from the committed
`data/synth-p-words.csv` (base row, then the `(u, 0)` and `(0, u)` rows).

    uv run --with unicorn --with capstone python tools/synth_unison_words.py capture \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap --out docs/research/data/synth-unison-words.csv

Output (derived counts only): one row per `(type, unison)`.
"""

from __future__ import annotations

import argparse
import csv
import math
import struct
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import synth_p_writer as w

UNISON_ID = 0x12C
WAVE_ID = 0x127
UNISON_VALUES = range(4)
FIELDS = [
    "type",
    "unison",
    "a",
    "b",
    "words",
    "changed_from_0",
    "other_changed",
    "copy_mismatch",
    "port_mismatch",
]


def compose(table: dict, t: int, u: int) -> dict[int, int]:
    """The block the engine port builds (`synth/p_unison.rs` `words_under`)."""
    out = dict(table.get((t, 0, 0), {}))
    if u:
        out.update(table.get((t, u, 0), {}))
        out.update(table.get((t, 0, u), {}))
    return out


def mismatches(captured: dict[int, int], port: dict[int, int]) -> list[int]:
    """P indices whose word differs, or that only one side writes."""
    return sorted(i for i in captured.keys() | port.keys() if captured.get(i) != port.get(i))


def outside(messages) -> dict[tuple, int]:  # noqa: ANN001
    """Last word per destination outside the slot 0 P block and MULTI record, on every chip."""
    return {
        (m.chip, m.core, m.path, m.dm_word): m.word2
        for m in messages
        if w.p_index(m.dm_word) is None
    }


def copy_mismatches(messages, block: dict[int, int]) -> int:  # noqa: ANN001
    """P window words that another chip is sent with a value unlike ORG core 2's."""
    last = {
        (m.chip, m.core, m.path, m.dm_word): m.word2
        for m in messages
        if w.p_index(m.dm_word) is not None and not (m.chip == "ORG" and m.core == 2)
    }
    return sum(1 for k, v in last.items() if block.get(w.p_index(k[3])) != v)


def changed_keys(now: dict, base: dict) -> int:
    """Destinations written in only one of two runs or written with another word."""
    return sum(1 for k in now.keys() | base.keys() if now.get(k) != base.get(k))


# Single oscillator stages: every panel type except MULTI (16..21) and SUPER (22..26).
SINGLE_STAGE_SKIP = range(16, 27)
GAIN_INDEX = 16


def f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def lane_power(block: dict[int, int]) -> float:
    """Phase-averaged output power of the two lanes: `P[16]^2` times the squared weights of
    `P[-16 + 4 o + l]` and `P[-13 + 4 o - l]` (the mix of `synth/p_unison.rs`)."""
    total = 0.0
    for osc in range(2):
        for lane in range(2):
            for index in (-16 + 4 * osc + lane, -13 + 4 * osc - lane):
                total += f32(block.get(index, 0)) ** 2
    return total * f32(block[GAIN_INDEX]) ** 2


def level_db(table: dict, t: int, u: int) -> float:
    """Level of Unison `u` against Unison 0 of type `t`, for lanes of unrelated phase."""
    return 10.0 * math.log10(lane_power(compose(table, t, u)) / lane_power(compose(table, t, 0)))


def levels(table: dict, types: list[int]) -> dict[int, list[float]]:
    """`{u: [dB]}` over the single oscillator stage types."""
    single = [t for t in types if t not in SINGLE_STAGE_SKIP]
    return {u: [level_db(table, t, u) for t in single] for u in (1, 2, 3)}


def panel_types(wave_types: Path) -> list[int]:
    with wave_types.open(encoding="utf-8") as fh:
        return sorted({int(r["type"]) for r in csv.DictReader(fh)})


def summary_row(
    t: int,
    u: int,
    a: int,
    b: int,
    block: dict,
    base: dict,
    table: dict,
    other: int = 0,
    copies: int = 0,
) -> dict:
    return {
        "type": t,
        "unison": u,
        "a": a,
        "b": b,
        "words": len(block),
        "changed_from_0": len(w.delta(block, base)),
        "other_changed": other,
        "copy_mismatch": copies,
        "port_mismatch": " ".join(map(str, mismatches(block, compose(table, t, u)))),
    }


def capture(code: Path, sram: Path, cache: Path, out: Path) -> int:  # pragma: no cover - firmware
    import arm_edit_capture as c
    import arm_emu as ae
    import arm_steady as ast
    import unicorn

    table = w.load_csv(Path(__file__).parents[1] / "docs/research/data/synth-p-words.csv")
    emu, _ = c.settled_emulator(code, sram, cache)
    emu.uc.mem_map(c.SCRATCH, ae.PAGE)
    stores = c.find_stores(emu)
    seen: list[int] = []
    emu.uc.hook_add(
        unicorn.UC_HOOK_CODE,
        lambda uc, *_: seen.append(uc.reg_read(unicorn.arm_const.UC_ARM_REG_R0)),
        begin=w.SENDER,
        end=w.SENDER,
    )
    rows = []
    for layer in (4, 5, 6):
        store = next(s for s in c.first_store_per_layer(stores) if s.layer == layer)
        ast_base = ast.snapshot(emu)
        emu.write32(c.value_cell(emu, store.address, WAVE_ID), 3 << 16)
        c.apply_value(emu, store.address, WAVE_ID, 3 << 16, 2000)
        strip = seen[-1]
        loaded = ast.snapshot(emu)
        pending = {}
        for u in UNISON_VALUES:
            ast.restore(emu, loaded)
            emu.install_dsp_ports()
            c.checked_messages(c.apply_value(emu, store.address, UNISON_ID, u), f"unison {u}")
            pending[u] = (emu.read32(strip + w.PENDING_A), emu.read32(strip + w.PENDING_B))
        print(f"layer {layer} strip {strip:#x} pending (a, b) by knob: {pending}", flush=True)
        if layer == 4:
            for t in range(w.TYPES):
                base: dict[int, int] = {}
                for u in UNISON_VALUES:
                    ast.restore(emu, loaded)
                    emu.install_dsp_ports()
                    a, b = pending[u]
                    emu.write32(strip + w.PENDING_TYPE, t)
                    emu.write32(strip + w.PENDING_A, a)
                    emu.write32(strip + w.PENDING_B, b)
                    emu.clear_messages()
                    ast.call_preserving(emu, w.APPLY, strip)
                    block = w.p_words(w.fold_core2(emu.messages))
                    rest = outside(emu.messages)
                    if u == 0:
                        base, rest0 = block, rest
                    n = changed_keys(rest, rest0)
                    copies = copy_mismatches(emu.messages, block)
                    rows.append(summary_row(t, u, a, b, block, base, table, n, copies))
        ast.restore(emu, ast_base)
        emu.install_dsp_ports()
    with out.open("w", encoding="utf-8", newline="") as fh:
        writer = csv.DictWriter(fh, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    bad = [r for r in rows if r["port_mismatch"]]
    print(f"{len(rows)} (type, unison) rows, {len(bad)} differ from the port")
    return 0


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    cp = sub.add_parser("capture")
    cp.add_argument("code", type=Path)
    cp.add_argument("sram", type=Path)
    cp.add_argument("--cache", type=Path, required=True)
    cp.add_argument("--out", type=Path, required=True)
    sub.add_parser("levels", help="phase-averaged level per Unison, from the committed words")
    ns = ap.parse_args(argv)
    if ns.cmd == "levels":
        data = Path(__file__).parents[1] / "docs/research/data"
        table = w.load_csv(data / "synth-p-words.csv")
        types = panel_types(data / "synth-wave-types.csv")
        for u, dbs in levels(table, types).items():
            print(f"unison {u}: {len(dbs)} types, {min(dbs):+.3f} to {max(dbs):+.3f} dB")
        return 0
    return capture(ns.code, ns.sram, ns.cache, ns.out)


if __name__ == "__main__":
    sys.exit(main())
