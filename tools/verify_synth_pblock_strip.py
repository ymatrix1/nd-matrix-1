"""Verify ``ASSUMED``/``EMPIRICAL`` constants in ``synth/p_block.rs`` and ``synth/strip_map.rs``.

Checks:
1. ``strip_map.rs`` cutoff ramp (``R_BASE = 0.36083``, ``R_STEP = 0.0079301``, ``R_MAX = 1.0111``)
   against ORG core 2 ``DM(0xB0BA2 + i)`` (``i = -50..=105``) in OS v1.66 ``bank0_CODE.bin``.
2. ``strip_map.rs`` envelope rate bounds and ``DECAY_TAU_FRACTION`` vs ``1 / ln(100)`` against
   ``docs/research/data/synth-env-rates-settled.csv``.
3. ``p_block.rs`` partner-lane assumption (``P[-14] = 0``, ``P[-10] = 0``) against
   ``docs/research/data/synth-p-words.csv``.

Zero firmware bytes or disassembly are stored in this script (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import math
import os
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "docs" / "research" / "data"
SETTLED_RATES_CSV = DATA_DIR / "synth-env-rates-settled.csv"
P_WORDS_CSV = DATA_DIR / "synth-p-words.csv"

SYNTH_DIR = ROOT / "crates" / "nord-core" / "src" / "synth"


def rust_const(name: str, path: Path = SYNTH_DIR / "strip_map.rs") -> float:
    """Return the numeric literal of `const <name>` in a Rust source file."""
    src = path.read_text(encoding="utf-8")
    m = re.search(rf"const\s+{name}\s*:\s*f(?:32|64)\s*=\s*([0-9_.]+)\s*;", src)
    if not m:
        raise ValueError(f"const {name} not found in {path}")
    return float(m.group(1).replace("_", ""))


R_BASE = rust_const("R_BASE")
R_STEP = rust_const("R_STEP")
R_MAX = rust_const("R_MAX", SYNTH_DIR / "fw_strip_cutoff.rs")
STRIP_PASS_FRAMES = rust_const("STRIP_PASS_FRAMES")
SY_FRAME_RATE_HZ = 43402.34
DECAY_TAU_FRACTION = rust_const("DECAY_TAU_FRACTION")

# ORG core 2 cutoff ramp table base (DM word address)
ORG_IMAGE_INDEX = 2
ORG_CORE_INDEX = 1
RAMP_TABLE_DM = 0xB0BA2
RAMP_I_LO = -50
RAMP_I_HI = 105
RAMP_LIN_LO = -45
RAMP_LIN_HI = 82
#: `DM(0xB0BA2 - 45)` as quoted in the `strip_map.rs` tag (9 decimals).
RAMP_NEG45 = 0.003975270
#: `(total, P[-14] != 0, P[-10] != 0, a=0 total, a=0 P[-14], a=0 P[-10])` quoted in `p_block.rs`.
P_COUNTS = (370, 291, 111, 74, 74, 11)


def _read_ramp_table(code_bytes: bytes) -> dict[int, float]:
    """Read ``DM(0xB0BA2 + i)`` floats for ``i = -50..=105`` from ORG core 2 SRAM."""
    tools_dir = str(ROOT / "tools")
    if tools_dir not in sys.path:
        sys.path.insert(0, tools_dir)
    import ns4_dsp_images
    import ns4_dsp_ldr

    chain = ns4_dsp_images.find_chain(code_bytes)
    off, length = chain[ORG_IMAGE_INDEX]
    org_bytes = code_bytes[off : off + length]
    blocks, _ = ns4_dsp_ldr.parse_blocks(org_bytes)
    cores = ns4_dsp_ldr.split_cores(blocks)
    sram = ns4_dsp_ldr.sram_image(org_bytes, cores[ORG_CORE_INDEX])
    return {
        i: struct.unpack_from("<f", sram, (RAMP_TABLE_DM + i) * 4)[0]
        for i in range(RAMP_I_LO, RAMP_I_HI + 1)
    }


def check_strip_cutoff_ramp(code_bytes: bytes) -> dict[str, object]:
    """Verify ``R_BASE``/``R_STEP``/``R_MAX`` and clamp boundary against ORG core 2."""
    table = _read_ramp_table(code_bytes)
    max_err = 0.0
    worst_i = RAMP_I_LO
    for i in range(RAMP_I_LO, RAMP_I_HI + 1):
        model = max(0.0, min(R_MAX, R_BASE + R_STEP * i))
        err = abs(model - table[i])
        if err > max_err:
            max_err = err
            worst_i = i

    xs = list(range(RAMP_LIN_LO, RAMP_LIN_HI + 1))
    ys = [table[i] for i in xs]
    mx = sum(xs) / len(xs)
    my = sum(ys) / len(ys)
    ols_step = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum((x - mx) ** 2 for x in xs)
    ols_base = my - ols_step * mx
    ols_max_err = max(abs(ols_base + ols_step * x - y) for x, y in zip(xs, ys))

    clamp_ok = table[-46] == 0.0 and abs(table[-45] - RAMP_NEG45) < 1e-9
    ok = clamp_ok and max_err <= 1.1e-6 and ols_max_err <= 1.0e-7
    return {
        "ok": ok,
        "count": len(table),
        "max_err": max_err,
        "worst_i": worst_i,
        "clamp_ok": clamp_ok,
        "val_neg46": table[-46],
        "val_neg45": table[-45],
        "val_0": table[0],
        "val_83": table[83],
        "ols_base": ols_base,
        "ols_step": ols_step,
        "ols_max_err": ols_max_err,
    }


def check_env_rate_bounds(csv_path: Path = SETTLED_RATES_CSV) -> dict[str, object]:
    """Verify envelope rate table bounds at ``STRIP_PASS_FRAMES = 2.0`` and ``1 / ln(100)``."""
    pps = SY_FRAME_RATE_HZ / STRIP_PASS_FRAMES
    by_idx: dict[int, tuple[float, float]] = {}
    with csv_path.open(newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            idx = int(row["index"])
            by_idx[idx] = (float(row["attack_coeff"]), float(row["decay_coeff"]))

    atk_lo = 1.0 / by_idx[-64][0] / pps
    atk_hi = 1.0 / by_idx[64][0] / pps
    dcy_lo = 1.0 / (1.0 - by_idx[-64][1]) / pps
    dcy_hi = 1.0 / (1.0 - by_idx[64][1]) / pps
    exact_fraction = 1.0 / math.log(100.0)
    fraction_delta = DECAY_TAU_FRACTION - exact_fraction

    ok = (
        abs(atk_lo - 0.0005) < 2e-5
        and abs(atk_hi - 46.0) < 1.0
        and abs(dcy_lo - 0.00067) < 5e-5
        and abs(dcy_hi - 9.2) < 0.3
    )
    return {
        "ok": ok,
        "count": len(by_idx),
        "atk_lo_s": atk_lo,
        "atk_hi_s": atk_hi,
        "dcy_tau_lo_s": dcy_lo,
        "dcy_tau_hi_s": dcy_hi,
        "exact_decay_fraction": exact_fraction,
        "decay_fraction_delta": fraction_delta,
    }


def check_p_block_partner_weights(csv_path: Path = P_WORDS_CSV) -> dict[str, object]:
    """Count configs where partner-lane weights ``P[-14]`` / ``P[-10]`` are non-zero."""
    by_cfg: dict[tuple[int, int, int], dict[int, float]] = {}
    with csv_path.open(newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            p = int(row["p_index"])
            if p in (-16, -14, -12, -10, -9):
                key = (int(row["type"]), int(row["a"]), int(row["b"]))
                by_cfg.setdefault(key, {})[p] = float(row["value"])

    total = len(by_cfg)
    nz14 = sum(1 for d in by_cfg.values() if d.get(-14, 0.0) != 0.0)
    nz10 = sum(1 for d in by_cfg.values() if d.get(-10, 0.0) != 0.0)
    a0 = [d for k, d in by_cfg.items() if k[1] == 0]
    a0_nz14 = sum(1 for d in a0 if d.get(-14, 0.0) != 0.0)
    a0_nz10 = sum(1 for d in a0 if d.get(-10, 0.0) != 0.0)

    return {
        "ok": (total, nz14, nz10, len(a0), a0_nz14, a0_nz10) == P_COUNTS,
        "total": total,
        "p14_nz": nz14,
        "p10_nz": nz10,
        "a0_total": len(a0),
        "a0_p14_nz": a0_nz14,
        "a0_p10_nz": a0_nz10,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bank0-code",
        type=Path,
        default=None,
        help="Path to OS v1.66 bank0_CODE.bin (or set NS4_BANK0_CODE).",
    )
    args = parser.parse_args(argv)

    code_path = args.bank0_code
    if code_path is None:
        env = os.environ.get("NS4_BANK0_CODE")
        code_path = Path(env) if env else ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"

    ok = True
    if code_path.is_file():
        ramp = check_strip_cutoff_ramp(code_path.read_bytes())
        ok = ok and bool(ramp["ok"])
        print(
            f"[ramp] ok={ramp['ok']} n={ramp['count']} max_err={ramp['max_err']:.3e} "
            f"(i={ramp['worst_i']}) ols_max_err={ramp['ols_max_err']:.3e} "
            f"clamp={ramp['clamp_ok']} base={ramp['ols_base']:.10f} step={ramp['ols_step']:.10f}"
        )
    else:
        print(f"[ramp] skipped (missing {code_path})")

    env_res = check_env_rate_bounds()
    ok = ok and bool(env_res["ok"])
    print(
        f"[env]  ok={env_res['ok']} n={env_res['count']} "
        f"atk={env_res['atk_lo_s']:.6f}..{env_res['atk_hi_s']:.3f}s "
        f"dcy_tau={env_res['dcy_tau_lo_s']:.6f}..{env_res['dcy_tau_hi_s']:.3f}s "
        f"1/ln100={env_res['exact_decay_fraction']:.6f} "
        f"delta={env_res['decay_fraction_delta']:+.6f}"
    )

    p_res = check_p_block_partner_weights()
    ok = ok and bool(p_res["ok"])
    print(
        f"[pblk] ok={p_res['ok']} total={p_res['total']} "
        f"P[-14]!=0={p_res['p14_nz']}/{p_res['total']} "
        f"P[-10]!=0={p_res['p10_nz']}/{p_res['total']} "
        f"(a=0: P[-14]!=0={p_res['a0_p14_nz']}/{p_res['a0_total']}, "
        f"P[-10]!=0={p_res['a0_p10_nz']}/{p_res['a0_total']})"
    )
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
