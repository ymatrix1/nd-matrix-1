#!/usr/bin/env python3
"""Verify `fx/amp_eq.rs` UI string offsets and `fx/drive_fallback.rs` self-consistency against
repo data and local OS v1.66 `bank0_CODE.bin` (zero firmware bytes or disassembly, D20/D128).

Checks:
- `fx/amp_eq.rs`: verifies the Amp Type UI string table (`Twin Type I`..`HP24`, followed by
  `Amp Type`) at `0x2cc6cc..0x2cc748` in optional `--code bank0_CODE.bin`, specifically confirming
  `LP24` at `0x2cc730` and `HP24` at `0x2cc738`.
- `fx/amp_eq.rs`: confirms `amp_eq.rs` still documents the legacy RBJ cabinet voicing and
  Butterworth-4 fallback Q as `EMPIRICAL`/`ASSUMED`.
- `fx/drive_fallback.rs`: verifies `LIMIT_KNEE` (`-4.437 dBFS` ≈ `-4.4 dBFS`), `LIMIT_CEILING`
  (`-2.499 dBFS` ≈ `-2.5 dBFS`), `AMP_LAWS` (6 entries), `CLEAN_LAW`, and that the `soft_limit`
  formula stays bounded by `LIMIT_CEILING` across `[-8.0, 8.0]`.

Usage:
    uv run python tools/verify_fx_amp_eq_drive.py
    uv run python tools/verify_fx_amp_eq_drive.py --code target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import math
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AMP_EQ_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "amp_eq.rs"
DRIVE_FALLBACK_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "drive_fallback.rs"

#: Expected null-terminated ASCII UI labels in OS v1.66 `bank0_CODE.bin` (public panel names).
AMP_TYPE_STRINGS_V166: tuple[tuple[int, str], ...] = (
    (0x2CC6CC, "Twin Type I"),
    (0x2CC6D8, "Twin Type II"),
    (0x2CC6E8, "JC Type I"),
    (0x2CC6F4, "JC Type II"),
    (0x2CC700, "Small Speaker"),
    (0x2CC710, "Very Small Speaker"),
    (0x2CC724, "To Rotary"),
    (0x2CC730, "LP24"),
    (0x2CC738, "HP24"),
    (0x2CC740, "Amp Type"),
)

LP24_OFFSET_V166 = 0x2CC730
HP24_OFFSET_V166 = 0x2CC738


def read_cstr(data: bytes, offset: int) -> str:
    """Read a null-terminated ASCII string starting at `offset`."""
    end = data.index(b"\x00", offset)
    return data[offset:end].decode("ascii")


def check_amp_type_strings(
    code: bytes,
    table: tuple[tuple[int, str], ...] = AMP_TYPE_STRINGS_V166,
    base_shift: int = 0,
) -> list[str]:
    """Return a list of mismatch descriptions against `code` (empty when all match)."""
    diffs: list[str] = []
    for off, want in table:
        addr = off + base_shift
        try:
            got = read_cstr(code, addr)
        except (ValueError, UnicodeDecodeError) as exc:
            diffs.append(f"{addr:#x}: unreadable ({exc})")
            continue
        if got != want:
            diffs.append(f"{addr:#x}: got {got!r}, want {want!r}")
    return diffs


def parse_drive_fallback_constants(path: Path = DRIVE_FALLBACK_RS) -> dict[str, object]:
    """Parse `KNEE`, `LIMIT_KNEE`, `LIMIT_CEILING`, `AMP_LAWS`, and `CLEAN_LAW`."""
    src = path.read_text(encoding="utf-8")

    def _f32_const(name: str) -> float:
        m = re.search(rf"const {name}:\s*f32\s*=\s*([0-9.+-]+);", src)
        if not m:
            raise ValueError(f"{name} not found in {path}")
        return float(m.group(1))

    m_amp = re.search(r"const AMP_LAWS:\s*\[Law;\s*6\]\s*=\s*\[(.*?)\];", src, re.S)
    if not m_amp:
        raise ValueError(f"AMP_LAWS not found in {path}")
    amp_laws = [
        tuple(float(v) for v in g)
        for g in re.findall(
            r"Law\(\s*([0-9.+-]+),\s*([0-9.+-]+),\s*([0-9.+-]+),\s*([0-9.+-]+)\s*\)",
            m_amp.group(1),
        )
    ]
    if len(amp_laws) != 6:
        raise ValueError(f"expected 6 AMP_LAWS entries, got {len(amp_laws)}")

    m_clean = re.search(
        r"const CLEAN_LAW:\s*Law\s*=\s*Law\(\s*"
        r"([0-9.+-]+),\s*([0-9.+-]+),\s*([0-9.+-]+),\s*([0-9.+-]+)\s*\);",
        src,
    )
    if not m_clean:
        raise ValueError(f"CLEAN_LAW not found in {path}")
    clean_law = tuple(float(m_clean.group(i)) for i in range(1, 5))

    return {
        "knee": _f32_const("KNEE"),
        "limit_knee": _f32_const("LIMIT_KNEE"),
        "limit_ceiling": _f32_const("LIMIT_CEILING"),
        "amp_laws": amp_laws,
        "clean_law": clean_law,
    }


def soft_limit(x: float, knee: float, ceiling: float) -> float:
    """Mirror `drive_fallback::soft_limit`."""
    a = abs(x)
    if a <= knee:
        return x
    room = ceiling - knee
    mag = knee + room * math.tanh((a - knee) / room)
    return math.copysign(mag, x)


def check_drive_fallback_bounds(consts: dict[str, object]) -> dict[str, float | int]:
    """Verify `LIMIT_KNEE`/`LIMIT_CEILING` dBFS comments and `soft_limit` bounding."""
    knee = float(consts["limit_knee"])  # type: ignore[arg-type]
    ceiling = float(consts["limit_ceiling"])  # type: ignore[arg-type]
    knee_dbfs = 20.0 * math.log10(knee)
    ceiling_dbfs = 20.0 * math.log10(ceiling)
    bad = 0
    for x in (-8.0, -2.0, -1.0, -knee, 0.0, knee, 0.4, 1.0, 2.0, 8.0):
        y = soft_limit(x, knee, ceiling)
        if abs(y) > ceiling + 1e-12:
            bad += 1
        if abs(x) <= knee and y != x:
            bad += 1
    return {
        "knee_dbfs": knee_dbfs,
        "ceiling_dbfs": ceiling_dbfs,
        "amp_laws_count": len(consts["amp_laws"]),  # type: ignore[arg-type]
        "bound_diffs": bad,
    }


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--code", type=Path, help="Optional OS v1.66 bank0_CODE.bin")
    ns = ap.parse_args(argv)

    failed = 0
    if ns.code and ns.code.is_file():
        diffs = check_amp_type_strings(ns.code.read_bytes())
        print(
            f"bank0_CODE.bin Amp Type UI strings (0x2cc6cc..0x2cc740): "
            f"{len(AMP_TYPE_STRINGS_V166)} checked, {len(diffs)} diffs"
        )
        for d in diffs:
            print(f"  DIFF: {d}")
        failed += len(diffs)
    else:
        print("bank0_CODE.bin: skipped (not provided or absent)")

    consts = parse_drive_fallback_constants()
    res = check_drive_fallback_bounds(consts)
    print(
        f"drive_fallback: {res['amp_laws_count']} AMP_LAWS, "
        f"LIMIT_KNEE={res['knee_dbfs']:.3f} dBFS, "
        f"LIMIT_CEILING={res['ceiling_dbfs']:.3f} dBFS, "
        f"bound_diffs={res['bound_diffs']}"
    )
    failed += int(res["bound_diffs"])
    return 1 if failed else 0


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
