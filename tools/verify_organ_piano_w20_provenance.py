#!/usr/bin/env python3
"""Verify Wave 20 organ provenance claims directly from Rust source against OS v1.66 dumps.

All numeric constants are parsed directly from the `.rs` source files (no duplicated Python
literals). Exits non-zero on verification failure or when an explicitly passed CLI path is
missing; prints ``SKIP`` and exits 0 only when default local reference paths are absent.

Checks:
1. ``organ/vox_bank.rs`` ``CUTOFF_RATIO`` (21 groups) against ``DM(0x95D26 + 12*g + ...)``
   in ``lle166/PNO/core1_sram.bin`` (intra-group equality, ``cA == cB``, DC gain, ratio error,
   and rebuilt ``c`` relative error).
2. ``organ/farfisa_wheels.rs`` ``DECAY_C0`` and ``LAST_ROW_EXPONENT`` against ``DM(0xC2950)``
   and ``DM(0xC2C1A)`` in ``lle166/PNO/core1_sram.bin`` (rows 0..=6 error, ``a + b = 1``,
   row 7 model error and nearest integer exponent, row 8 ``a = 0, b = 1``).
3. ``organ/vox_shaper.rs`` ``SINC_SCALE``, ``SHIFT``, ``ALPHA`` against the 1,025-point LUT
   at ``DM(0xE2512 - 512..=0xE2512 + 512)`` in ``lle166/PNO/core1_sram.bin`` (reports RMS/max
   error; kept ``EMPIRICAL``).
4. Reports (without failing) the known divergence between ``farfisa_wheels.rs``
   ``DSP_FRAME_RATE`` and ``lane_mix.rs`` ``FIRMWARE_FRAME_RATE_HZ`` / ARM literal
   ``0x47298A58`` in ``bank0_CODE.bin``.
"""

from __future__ import annotations

import argparse
import math
import pathlib
import re
import struct
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_PNO_SRAM = pathlib.Path(
    r"C:\dev\nord-stage-4-emulator\.reference\lle166\PNO\core1_sram.bin"
)
DEFAULT_ARM_CODE = pathlib.Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin")

VOX_BANK_RS = REPO_ROOT / "crates" / "nord-core" / "src" / "organ" / "vox_bank.rs"
FARFISA_WHEELS_RS = REPO_ROOT / "crates" / "nord-core" / "src" / "organ" / "farfisa_wheels.rs"
VOX_SHAPER_RS = REPO_ROOT / "crates" / "nord-core" / "src" / "organ" / "vox_shaper.rs"
LANE_MIX_RS = REPO_ROOT / "crates" / "nord-core" / "src" / "organ" / "lane_mix.rs"

VOX_LP_BASE = 0x95D26
VOX_SHAPER_CENTER = 0xE2512
FARFISA_TABLE_BASE = 0xC2950
FARFISA_COUNTS_BASE = 0xC2C1A
ARM_FS_LITERAL = 0x47298A58


def _clean_num(raw: str) -> str:
    return raw.strip().replace("_", "")


def parse_scalar_const(text: str, name: str) -> float:
    """Parse a Rust scalar ``const NAME: <type> = <expr>;`` (supports hex and ``as f64``)."""
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*[A-Za-z0-9_]+\s*=\s*([^;]+);", text)
    if not m:
        raise ValueError(f"constant {name} not found")
    expr = m.group(1).strip()
    expr = re.sub(r"\s+as\s+[A-Za-z0-9_]+", "", expr).strip()
    if expr.startswith(("0x", "0X")):
        return float(int(_clean_num(expr), 16))
    return float(_clean_num(expr))


def parse_int_const(text: str, name: str) -> int:
    val = parse_scalar_const(text, name)
    if not val.is_integer():
        raise ValueError(f"constant {name} is not an integer: {val}")
    return int(val)


def parse_f32_array(text: str, name: str, expected_len: int) -> list[float]:
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\[f32;\s*{expected_len}\]\s*=\s*\[([^\]]+)\];",
        text,
        re.S,
    )
    if not m:
        raise ValueError(f"array {name}: [f32; {expected_len}] not found")
    vals = [float(_clean_num(tok)) for tok in m.group(1).split(",") if tok.strip()]
    if len(vals) != expected_len:
        raise ValueError(f"{name}: expected {expected_len} items, got {len(vals)}")
    return vals


def _dm_u32(sram: bytes, addr: int) -> int:
    return struct.unpack_from("<I", sram, addr * 4)[0]


def _dm_f32(sram: bytes, addr: int) -> float:
    return struct.unpack_from("<f", sram, addr * 4)[0]


def verify_vox_cutoff_ratios(sram: bytes, vox_bank_text: str) -> tuple[bool, str]:
    ratios = parse_f32_array(vox_bank_text, "CUTOFF_RATIO", 21)
    rate_base = parse_scalar_const(vox_bank_text, "RATE_BASE")
    counts = parse_scalar_const(vox_bank_text, "COUNTS")

    max_intra = 0.0
    max_ca_cb = 0.0
    max_dc_err = 0.0
    max_ratio_err = 0.0
    max_c_rel_err = 0.0

    for g in range(21):
        base = VOX_LP_BASE + 12 * g
        cas = [_dm_f32(sram, base + 4 + j) for j in range(4)]
        cbs = [_dm_f32(sram, base + j) for j in range(4)]
        ccs = [_dm_f32(sram, base + 8 + j) for j in range(4)]
        max_intra = max(max_intra, max(cas) - min(cas))
        for ca, cb, cc in zip(cas, cbs, ccs):
            max_ca_cb = max(max_ca_cb, abs(ca - cb))
            max_dc_err = max(max_dc_err, abs((ca + cb + cc) - 1.0))

        ca0 = cas[0]
        f0 = 0.5 * rate_base * (2.0 ** (4 * g / 12.0)) / counts
        exact_ratio = math.atan(ca0 / (1.0 - ca0)) / math.pi / f0
        t = math.tan(math.pi * ratios[g] * f0)
        c_rebuilt = t / (1.0 + t)
        max_ratio_err = max(max_ratio_err, abs(ratios[g] - exact_ratio))
        max_c_rel_err = max(max_c_rel_err, abs(c_rebuilt - ca0) / ca0)

    ok = (
        max_intra == 0.0
        and max_ca_cb == 0.0
        and max_dc_err < 1e-6
        and max_ratio_err < 6e-5
        and max_c_rel_err < 5e-5
    )
    msg = (
        f"vox_bank.CUTOFF_RATIO: {'PASS' if ok else 'FAIL'} "
        f"(intra={max_intra:.2e}, ca-cb={max_ca_cb:.2e}, dc_err={max_dc_err:.2e}, "
        f"ratio_err={max_ratio_err:.2e}, c_rel_err={max_c_rel_err:.2e})"
    )
    return ok, msg


def verify_farfisa_decay(sram: bytes, farfisa_text: str) -> tuple[bool, str]:
    decay_c0 = parse_scalar_const(farfisa_text, "DECAY_C0")
    last_exp = parse_int_const(farfisa_text, "LAST_ROW_EXPONENT")

    t = FARFISA_TABLE_BASE
    max_a_err_06 = 0.0
    max_rel_06 = 0.0
    max_b_err = 0.0
    max_a_err_7 = 0.0
    r7_log2_exps: list[float] = []
    row8_ok = True

    for pair in range(6):
        rows = _dm_u32(sram, FARFISA_COUNTS_BASE + pair)
        for r in range(rows):
            for lane in range(2):
                osc = 2 * pair + lane
                a = _dm_f32(sram, t + 4 + lane)
                b = _dm_f32(sram, t + 6 + lane)
                max_b_err = max(max_b_err, abs((a + b) - 1.0))
                semi = 2.0 ** (osc / 12.0)
                if r < 7:
                    want = math.exp(-decay_c0 * (2.0**r) * semi)
                    err = abs(a - want)
                    max_a_err_06 = max(max_a_err_06, err)
                    max_rel_06 = max(max_rel_06, err / a if a > 0.0 else err)
                elif r == 7:
                    want = math.exp(-decay_c0 * (2.0**last_exp) * semi)
                    max_a_err_7 = max(max_a_err_7, abs(a - want))
                    if a > 0.0:
                        r7_log2_exps.append(math.log2(-math.log(a) / (decay_c0 * semi)))
                else:
                    row8_ok = row8_ok and (a == 0.0 and b == 1.0)
            t += 8

    nearest_ok = len(r7_log2_exps) == 12 and all(round(v) == last_exp for v in r7_log2_exps)
    ok = (
        max_a_err_06 < 2e-6
        and max_rel_06 < 3e-6
        and max_b_err < 1e-6
        and max_a_err_7 < 1e-8
        and nearest_ok
        and row8_ok
    )
    lo = min(r7_log2_exps) if r7_log2_exps else float("nan")
    hi = max(r7_log2_exps) if r7_log2_exps else float("nan")
    msg = (
        f"farfisa_wheels.DECAY_C0/LAST_ROW_EXPONENT: {'PASS' if ok else 'FAIL'} "
        f"(rows0..6 abs={max_a_err_06:.2e} rel={max_rel_06:.2e}, a+b-1={max_b_err:.2e}, "
        f"row7 abs={max_a_err_7:.2e} log2_exp={lo:.4f}..{hi:.4f}, row8_exact={row8_ok})"
    )
    return ok, msg


def _sinc(x: float) -> float:
    return 1.0 if abs(x) < 1e-12 else math.sin(math.pi * x) / (math.pi * x)


def _blackman(u: float, alpha: float) -> float:
    if abs(u) > 1.0:
        return 0.0
    return (
        (1.0 - alpha) / 2.0
        + 0.5 * math.cos(math.pi * u)
        + alpha / 2.0 * math.cos(2.0 * math.pi * u)
    )


def verify_vox_shaper_fit(sram: bytes, shaper_text: str) -> tuple[bool, str]:
    points = parse_int_const(shaper_text, "TABLE_POINTS")
    half = parse_int_const(shaper_text, "TABLE_HALF")
    sinc_scale = parse_scalar_const(shaper_text, "SINC_SCALE")
    shift = parse_scalar_const(shaper_text, "SHIFT")
    alpha = parse_scalar_const(shaper_text, "ALPHA")

    kernel = [
        _sinc((j - half + shift) / sinc_scale) * _blackman((j - half + shift) / half, alpha)
        for j in range(points)
    ]
    total = sum(kernel)
    acc = 0.0
    model = []
    for k in kernel:
        acc += k
        model.append(-1.0 + 2.0 * (acc - 0.5 * k) / total)

    fw = [_dm_f32(sram, VOX_SHAPER_CENTER + i) for i in range(-half, half + 1)]
    errs = [abs(a - b) for a, b in zip(model, fw)]
    rms = math.sqrt(sum(e * e for e in errs) / len(errs))
    max_err = max(errs)
    max_i = errs.index(max_err) - half
    ok = rms < 2.5e-4 and max_err < 6.0e-4
    msg = (
        f"vox_shaper.blep_fit (EMPIRICAL): {'PASS' if ok else 'FAIL'} "
        f"(rms={rms:.3e}, max={max_err:.3e} at i={max_i:+d})"
    )
    return ok, msg


def report_frame_rate_divergence(
    arm_code: bytes | None, farfisa_text: str, lane_mix_text: str
) -> str:
    farfisa_fs = parse_scalar_const(farfisa_text, "DSP_FRAME_RATE")
    fw_fs = parse_scalar_const(lane_mix_text, "FIRMWARE_FRAME_RATE_HZ")
    diff_hz = farfisa_fs - fw_fs
    diff_cents = 1200.0 * math.log2(farfisa_fs / fw_fs)
    lit_note = ""
    if arm_code is not None:
        lit = struct.pack("<I", ARM_FS_LITERAL)
        offs = []
        pos = 0
        while True:
            idx = arm_code.find(lit, pos)
            if idx < 0:
                break
            offs.append(hex(idx))
            pos = idx + 1
        lit_note = f", ARM 0x{ARM_FS_LITERAL:08X} at {offs}"
    return (
        f"INFO divergence: farfisa_wheels.DSP_FRAME_RATE={farfisa_fs} vs "
        f"lane_mix.FIRMWARE_FRAME_RATE_HZ={fw_fs} "
        f"(delta={diff_hz:+.5f} Hz, {diff_cents:+.4f} cent{lit_note})"
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument(
        "--pno-sram", type=pathlib.Path, default=None, help="Path to lle166/PNO/core1_sram.bin"
    )
    ap.add_argument("--arm-code", type=pathlib.Path, default=None, help="Path to bank0_CODE.bin")
    args = ap.parse_args(argv)

    pno_path = args.pno_sram if args.pno_sram is not None else DEFAULT_PNO_SRAM
    arm_path = args.arm_code if args.arm_code is not None else DEFAULT_ARM_CODE

    if not pno_path.exists():
        if args.pno_sram is not None:
            print(f"ERROR: explicit --pno-sram not found: {pno_path}", file=sys.stderr)
            return 1
        print(f"SKIP: default PNO SRAM not found: {pno_path}")
        return 0

    if args.arm_code is not None and not arm_path.exists():
        print(f"ERROR: explicit --arm-code not found: {arm_path}", file=sys.stderr)
        return 1

    sram = pno_path.read_bytes()
    arm_code = arm_path.read_bytes() if arm_path.exists() else None

    vox_bank_text = VOX_BANK_RS.read_text(encoding="utf-8")
    farfisa_text = FARFISA_WHEELS_RS.read_text(encoding="utf-8")
    shaper_text = VOX_SHAPER_RS.read_text(encoding="utf-8")
    lane_mix_text = LANE_MIX_RS.read_text(encoding="utf-8")

    results = [
        verify_vox_cutoff_ratios(sram, vox_bank_text),
        verify_farfisa_decay(sram, farfisa_text),
        verify_vox_shaper_fit(sram, shaper_text),
    ]
    for _, msg in results:
        print(msg)
    print(report_frame_rate_divergence(arm_code, farfisa_text, lane_mix_text))

    return 0 if all(ok for ok, _ in results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
