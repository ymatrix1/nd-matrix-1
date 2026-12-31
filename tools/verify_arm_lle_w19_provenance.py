#!/usr/bin/env python3
"""Verify Wave 19 provenance tags in nord-arm and nord-lle against local OS v1.66 references.

Parses every constant directly from the Rust source files (no duplicated Python literals):
- ``TIMER_IRQ`` from ``crates/nord-arm/src/machine/boot.rs``
- ``PIANO_TYPE_WORD`` and ``BACKUP_CNSP_OFFSET`` from ``crates/nord-arm/src/machine/library.rs``
- ``CPU_HZ`` and ``TIMER_HZ`` from ``crates/nord-lle/src/tick_budget.rs`` (cross-check only;
  board PLL0 remains ASSUMED because bank0 does not program PLL0)

Exit codes:
- 0: all checks passed, or default local reference files are absent (clean SKIP)
- 1: verification mismatch, parse error, or missing explicitly supplied CLI path
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FW_DIR = Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked")
DEFAULT_NS4B = Path(
    r"C:\dev\nord-stage-4-emulator\.reference\Nord Stage 4 Factory Restore RevK v1.66.ns4b"
)

BOOT_RS = ROOT / "crates/nord-arm/src/machine/boot.rs"
LIBRARY_RS = ROOT / "crates/nord-arm/src/machine/library.rs"
TICK_BUDGET_RS = ROOT / "crates/nord-lle/src/tick_budget.rs"

LOAD_BASE = 0xC000_0000
TIMER0_BASE = 0x01C2_0000


def parse_rust_int_const(path: Path, name: str) -> int:
    """Parse a single integer ``const <name>: <type> = <value>;`` from a Rust file."""
    text = path.read_text(encoding="utf-8")
    pattern = re.compile(
        rf"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*"
        rf"(0x[0-9A-Fa-f_]+|[0-9_]+)\s*;",
        re.MULTILINE,
    )
    match = pattern.search(text)
    if not match:
        raise ValueError(f"Constant {name} not found in {path}")
    raw = match.group(1).replace("_", "")
    return int(raw, 16) if raw.lower().startswith("0x") else int(raw, 10)


def find_timer_irq(code: bytes) -> list[tuple[int, int]]:
    """Return list of (addr, irq_imm) for Timer0 TIM34 constructor sites in ARM code."""
    base_pat = struct.pack("<I", TIMER0_BASE)
    results: list[tuple[int, int]] = []
    n = len(code)
    pos = 0
    while True:
        idx = code.find(base_pat, pos)
        if idx < 0:
            break
        pos = idx + 4
        if idx % 4 != 0:
            continue
        target = LOAD_BASE + idx
        lo = max(0, idx - 4096)
        hi = min(n - 16, idx + 4096)
        for off in range(lo, hi, 4):
            w = struct.unpack_from("<I", code, off)[0]
            # ARM LDR r3, [pc, #+-imm12]
            if (w & 0x0F7F_F000) != 0x051F_3000:
                continue
            imm = w & 0xFFF
            up = (w >> 23) & 1
            addr = LOAD_BASE + off
            ea = addr + 8 + (imm if up else -imm)
            if ea != target:
                continue
            # Check constructor pattern around the LDR: CMP r1, #1 before, MOVNE/MOVEQ r2 after
            if off < 16 or off + 16 > n:
                continue
            w_cmp = struct.unpack_from("<I", code, off - 16)[0]
            w_movne = struct.unpack_from("<I", code, off + 8)[0]
            w_moveq = struct.unpack_from("<I", code, off + 12)[0]
            if (
                w_cmp == 0xE351_0001  # CMP r1, #1
                and (w_movne & 0xFFFF_FF00) == 0x13A0_2000  # MOVNE r2, #imm8
                and (w_moveq & 0xFFFF_FF00) == 0x03A0_2000  # MOVEQ r2, #imm8
            ):
                results.append((addr + 12, w_moveq & 0xFF))
    return results


def find_piano_type_word_checks(code: bytes, word: int) -> tuple[list[int], list[int]]:
    """Return (pool_addrs, check_addrs) for LDR r3, =word followed by CMP r6, r3."""
    pat = struct.pack("<I", word)
    pool_addrs: list[int] = []
    check_addrs: list[int] = []
    n = len(code)
    pos = 0
    while True:
        idx = code.find(pat, pos)
        if idx < 0:
            break
        pos = idx + 4
        if idx % 4 != 0:
            continue
        target = LOAD_BASE + idx
        pool_addrs.append(target)
        lo = max(0, idx - 4096)
        hi = min(n - 8, idx + 4096)
        for off in range(lo, hi, 4):
            w = struct.unpack_from("<I", code, off)[0]
            if (w & 0x0F7F_F000) != 0x051F_3000:
                continue
            imm = w & 0xFFF
            up = (w >> 23) & 1
            addr = LOAD_BASE + off
            ea = addr + 8 + (imm if up else -imm)
            if ea != target:
                continue
            w_next = struct.unpack_from("<I", code, off + 4)[0]
            if w_next == 0xE156_0003:  # CMP r6, r3
                check_addrs.append(addr)
    return pool_addrs, check_addrs


def find_aligned_u32(code: bytes, value: int) -> list[int]:
    """Return aligned virtual addresses where little-endian u32 ``value`` appears."""
    pat = struct.pack("<I", value)
    hits: list[int] = []
    pos = 0
    while True:
        idx = code.find(pat, pos)
        if idx < 0:
            break
        if idx % 4 == 0:
            hits.append(LOAD_BASE + idx)
        pos = idx + 4
    return hits


def find_cnsp_at_offset(
    ns4b_path: Path, cnsp_offset: int, max_bytes: int = 64 * 1024 * 1024
) -> int:
    """Count CBIN headers in the leading bytes of an .ns4b backup with CNSP at ``cnsp_offset``."""
    with ns4b_path.open("rb") as f:
        data = f.read(max_bytes)
    hits = 0
    pos = 0
    while True:
        idx = data.find(b"CBIN", pos)
        if idx < 0:
            break
        end = idx + cnsp_offset + 4
        if end <= len(data) and data[idx + cnsp_offset : end] == b"CNSP":
            hits += 1
        pos = idx + 4
    return hits


def verify(
    *,
    fw_dir: Path,
    ns4b_path: Path,
    boot_rs: Path = BOOT_RS,
    library_rs: Path = LIBRARY_RS,
    tick_budget_rs: Path = TICK_BUDGET_RS,
) -> list[str]:
    """Run all Wave 19 checks and return a list of failure messages (empty = pass)."""
    errors: list[str] = []

    timer_irq = parse_rust_int_const(boot_rs, "TIMER_IRQ")
    piano_type_word = parse_rust_int_const(library_rs, "PIANO_TYPE_WORD")
    backup_cnsp_offset = parse_rust_int_const(library_rs, "BACKUP_CNSP_OFFSET")
    cpu_hz = parse_rust_int_const(tick_budget_rs, "CPU_HZ")
    timer_hz = parse_rust_int_const(tick_budget_rs, "TIMER_HZ")

    bank0 = (fw_dir / "bank0_CODE.bin").read_bytes()
    bank1 = (fw_dir / "bank1_CODE.bin").read_bytes()

    # 1. TIMER_IRQ in bank0 and bank1 Timer0 TIM34 constructor
    for name, img in (("bank0", bank0), ("bank1", bank1)):
        sites = find_timer_irq(img)
        if not sites:
            errors.append(f"TIMER_IRQ: no Timer0 TIM34 constructor found in {name}_CODE.bin")
        else:
            mismatched = [(hex(a), v) for a, v in sites if v != timer_irq]
            if mismatched:
                errors.append(
                    f"TIMER_IRQ mismatch in {name}_CODE.bin: rust={timer_irq}, fw={mismatched}"
                )
            else:
                print(
                    f"PASS TIMER_IRQ ({name}_CODE.bin): {timer_irq} at "
                    f"{', '.join(hex(a) for a, _ in sites)} (error 0)"
                )

    # 2. PIANO_TYPE_WORD in bank0_CODE.bin
    pool_addrs, check_addrs = find_piano_type_word_checks(bank0, piano_type_word)
    if not pool_addrs or not check_addrs:
        errors.append(
            f"PIANO_TYPE_WORD mismatch in bank0_CODE.bin: rust={piano_type_word:#010x} "
            f"(pools={len(pool_addrs)}, checks={len(check_addrs)})"
        )
    else:
        print(
            f"PASS PIANO_TYPE_WORD (bank0_CODE.bin): {piano_type_word:#010x} "
            f"pool={[hex(a) for a in pool_addrs]} checks={[hex(a) for a in check_addrs]} (error 0)"
        )

    # 3. BACKUP_CNSP_OFFSET in factory .ns4b
    cnsp_hits = find_cnsp_at_offset(ns4b_path, backup_cnsp_offset)
    if cnsp_hits == 0:
        errors.append(
            f"BACKUP_CNSP_OFFSET mismatch in {ns4b_path.name}: "
            f"0 CBIN entries with CNSP at +{backup_cnsp_offset:#x}"
        )
    else:
        print(
            f"PASS BACKUP_CNSP_OFFSET ({ns4b_path.name}): {cnsp_hits} CBIN entries "
            f"with CNSP at +{backup_cnsp_offset:#x} (error 0)"
        )

    # 4. Informational cross-check of CPU_HZ and CPU_HZ // 2 (PLL0 itself remains ASSUMED)
    half_hz = cpu_hz // 2
    if cpu_hz % 2 != 0 or cpu_hz % timer_hz != 0:
        errors.append(f"tick_budget clock arithmetic failed: CPU_HZ={cpu_hz}, TIMER_HZ={timer_hz}")
    else:
        b0_cpu = find_aligned_u32(bank0, cpu_hz)
        b1_cpu = find_aligned_u32(bank1, cpu_hz)
        b0_half = find_aligned_u32(bank0, half_hz)
        b1_half = find_aligned_u32(bank1, half_hz)
        if not (b0_cpu and b1_cpu and b0_half and b1_half):
            errors.append(
                f"tick_budget CPU_HZ={cpu_hz} cross-check failed: "
                f"b0={len(b0_cpu)} b1={len(b1_cpu)} half_b0={len(b0_half)} half_b1={len(b1_half)}"
            )
        else:
            print(
                f"INFO CPU_HZ ({cpu_hz} Hz, PLL0 remains ASSUMED): "
                f"bank0={[hex(a) for a in b0_cpu]} bank1={[hex(a) for a in b1_cpu]}; "
                f"half ({half_hz} Hz): bank0={[hex(a) for a in b0_half]} "
                f"bank1={[hex(a) for a in b1_half]}"
            )

    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--fw-dir", type=Path, help="Directory with bank0_CODE.bin and bank1_CODE.bin")
    ap.add_argument("--ns4b", type=Path, help="Path to OS v1.66 factory .ns4b backup")
    args = ap.parse_args(argv)

    explicit = args.fw_dir is not None or args.ns4b is not None
    fw_dir = args.fw_dir if args.fw_dir is not None else DEFAULT_FW_DIR
    ns4b = args.ns4b if args.ns4b is not None else DEFAULT_NS4B

    missing = [
        p for p in (fw_dir / "bank0_CODE.bin", fw_dir / "bank1_CODE.bin", ns4b) if not p.is_file()
    ]
    if missing:
        msg = ", ".join(str(p) for p in missing)
        if explicit:
            print(f"ERROR: required reference file(s) missing: {msg}", file=sys.stderr)
            return 1
        print(f"SKIP: local reference file(s) absent: {msg}")
        return 0

    try:
        errors = verify(fw_dir=fw_dir, ns4b_path=ns4b)
    except (OSError, ValueError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
