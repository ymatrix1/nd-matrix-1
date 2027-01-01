#!/usr/bin/env python3
"""Verify provenance constants in `synth/fw_fm/voice.rs` and `synth/fw_stages/mod.rs`.

Checks derived invariants against local OS v1.66 `bank0_CODE.bin`,
`ORG/core2_sram.bin`, and committed `docs/research/data/synth-p-words.csv`:
- `F_SY` ARM literal at `bank0_CODE@0x1BF74C` (`44_444_000 / 1024`).
- `W_CLIP` (`DM(0xC1478)`), `W_PER_SEMITONE` (`2 << (DM(0xC147A) & 0x3F)`),
  and the pitch table at `DM(0xC1476)` in `ORG/core2_sram.bin`.
- Absence of `P[-5]` for FM strip types 49..53 in `synth-p-words.csv`.
- Equal weights of the 8 words `P[-16..-9]` of SUPER 0 (type 22, `a=0, b=0`); their sum is
  doubled for the other lane (assumed, not read). No check here reads the Rust stages.
- Divergence of MULTI (types 16..21, `a=0, b=0`) from equal 1/3 weights.

Only derived numbers are printed; firmware binaries stay local (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import math
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CSV = ROOT / "docs/research/data/synth-p-words.csv"

F_SY_OFFSET = 0x1BF74C
F_SY_EXPECTED = 44_444_000.0 / 1024.0
DM_PITCH_TABLE = 0xC1476
DM_W_CLIP = 0xC1478
DM_PITCH_FIELD = 0xC147A
W_CLIP_EXPECTED = 0x5800_0000
W_PER_SEMITONE_EXPECTED = 1 << 24
MIDI_60_ADDR = 0xB069B


def load_p_words(csv_path: Path) -> dict[tuple[int, int, int, int], tuple[int, float]]:
    """Return `{(type, a, b, p_index): (raw_u32, float_val)}`."""
    out: dict[tuple[int, int, int, int], tuple[int, float]] = {}
    with csv_path.open(encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            key = (int(row["type"]), int(row["a"]), int(row["b"]), int(row["p_index"]))
            out[key] = (int(row["word"], 16), float(row["value"]))
    return out


def check_f_sy(code: bytes) -> dict[str, float | int | bool]:
    word = struct.unpack_from("<I", code, F_SY_OFFSET)[0]
    val = struct.unpack("<f", struct.pack("<I", word))[0]
    err = abs(val - F_SY_EXPECTED)
    return {"word": word, "value": val, "error": err, "ok": err == 0.0}


def check_pitch_words(sram: bytes) -> dict[str, float | int | bool]:
    tbl = struct.unpack_from("<I", sram, DM_PITCH_TABLE * 4)[0]
    w_clip = struct.unpack_from("<I", sram, DM_W_CLIP * 4)[0]
    pos = struct.unpack_from("<I", sram, DM_PITCH_FIELD * 4)[0] & 0x3F
    w_per_semi = 2 << pos
    max_step_err = 0.0
    for i in range(24):
        e0 = struct.unpack_from("<f", sram, (tbl + i) * 4)[0]
        e1 = struct.unpack_from("<f", sram, (tbl + i + 1) * 4)[0]
        max_step_err = max(max_step_err, abs((e1 / e0) - 2.0 ** (1.0 / 24.0)))
    max_rel_err = 0.0
    for k in range(-24, 25):
        got = struct.unpack_from("<f", sram, (MIDI_60_ADDR + k) * 4)[0]
        want = (440.0 * 2.0 ** ((60.0 + k / 2.0 - 69.0) / 12.0)) / F_SY_EXPECTED
        max_rel_err = max(max_rel_err, abs(got / want - 1.0))
    ok = (
        w_clip == W_CLIP_EXPECTED
        and pos == 23
        and w_per_semi == W_PER_SEMITONE_EXPECTED
        and tbl == MIDI_60_ADDR
        and max_step_err <= 5e-6
        and max_rel_err <= 5e-6
    )
    return {
        "table_addr": tbl,
        "w_clip": w_clip,
        "pos": pos,
        "w_per_semitone": w_per_semi,
        "max_step_err": max_step_err,
        "max_rel_err": max_rel_err,
        "ok": ok,
    }


def check_csv(p_words: dict[tuple[int, int, int, int], tuple[int, float]]) -> dict[str, object]:
    fm_p5 = [(ty, p_words[(ty, 0, 0, -5)]) for ty in range(49, 54) if (ty, 0, 0, -5) in p_words]

    g22 = p_words[(22, 0, 0, 16)][1]
    w22 = [p_words[(22, 0, 0, k)][1] for k in range(-16, -8)]
    per_voice_err = max(abs(g22 * w - 1.0 / 16.0) for w in w22)
    sum_16 = 2.0 * sum(g22 * w for w in w22)
    sum_err = abs(sum_16 - 1.0)
    super0_equal = max(abs(w - w22[0]) for w in w22) == 0.0 and sum_err <= 1e-6

    multi_summary: dict[int, dict[str, object]] = {}
    all_multi_divergent = True
    for ty in range(16, 22):
        gain = p_words[(ty, 0, 0, 16)][1]
        lane_x = [p_words.get((ty, 0, 0, k), (0, 0.0))[1] for k in (-16, -12, -8)]
        cross_x = [p_words.get((ty, 0, 0, k), (0, 0.0))[1] for k in (-13, -9, -5)]
        equal = len({round(v, 6) for v in lane_x}) == 1 and all(v == 0.0 for v in cross_x)
        if equal:
            all_multi_divergent = False
        multi_summary[ty] = {"gain": gain, "lane_x": lane_x, "cross_x": cross_x}

    return {
        "fm_p5_rows": fm_p5,
        "fm_p5_absent": len(fm_p5) == 0,
        "super0_gain": g22,
        "super0_per_voice_err": per_voice_err,
        "super0_sum_16": sum_16,
        "super0_sum_err": sum_err,
        "super0_ok": super0_equal and math.isfinite(sum_16),
        "multi": multi_summary,
        "multi_all_divergent": all_multi_divergent,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--code", type=Path, help="Local OS v1.66 bank0_CODE.bin")
    ap.add_argument("--sram", type=Path, help="Local LLE ORG/core2_sram.bin")
    ap.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    ns = ap.parse_args(argv)

    ok = True
    csv_res = check_csv(load_p_words(ns.csv))
    print(f"FM P[-5] absent (types 49..53): {csv_res['fm_p5_absent']}")
    print(
        f"SUPER 0 (type 22): sum16={csv_res['super0_sum_16']:.8f} "
        f"err={csv_res['super0_sum_err']:.2e} "
        f"per_voice_err={csv_res['super0_per_voice_err']:.2e} ok={csv_res['super0_ok']}"
    )
    print(f"MULTI (types 16..21) all divergent from equal 1/3: {csv_res['multi_all_divergent']}")
    ok = ok and bool(
        csv_res["fm_p5_absent"] and csv_res["super0_ok"] and csv_res["multi_all_divergent"]
    )

    if ns.code is not None:
        fsy = check_f_sy(ns.code.read_bytes())
        print(
            f"F_SY@0x{F_SY_OFFSET:X}: 0x{fsy['word']:08X} = {fsy['value']!r} "
            f"err={fsy['error']:.2e} ok={fsy['ok']}"
        )
        ok = ok and bool(fsy["ok"])

    if ns.sram is not None:
        pw = check_pitch_words(ns.sram.read_bytes())
        print(
            f"ORG core2: W_CLIP=0x{pw['w_clip']:08X} pos={pw['pos']} "
            f"W_PER_SEMITONE={pw['w_per_semitone']} "
            f"step_err={pw['max_step_err']:.2e} rel_err={pw['max_rel_err']:.2e} ok={pw['ok']}"
        )
        ok = ok and bool(pw["ok"])

    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
