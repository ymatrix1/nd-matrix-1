#!/usr/bin/env python3
"""Verify Wave 19 provenance tags in nord-arm and nord-lle against local OS v1.66 references.

Every constant is read from the Rust source files (no duplicated Python literals):
- ``TIMER_IRQ`` from ``crates/nord-arm/src/machine/boot.rs``
- ``PIANO_TYPE_WORD`` and ``BACKUP_CNSP_OFFSET`` from ``crates/nord-arm/src/machine/library.rs``
- ``CPU_HZ`` and ``TIMER_HZ`` from ``crates/nord-lle/src/tick_budget.rs`` (cross-check only;
  board PLL0 remains ASSUMED because bank0 does not program PLL0)

Instructions are matched by their decoded fields (operation, condition, immediate, register
links); no instruction word of the firmware is stored here.

Local data, never committed: `bank0_CODE.bin` and `bank1_CODE.bin` (`--fw-dir`, else the
directory of `NS4_ARM_CODE`, else `target/fw_unpacked`) and the factory backup (`--ns4b`, else
`NS4_FACTORY_BACKUP`, else `.reference/`).

Exit codes:
- 0: all checks passed, or default local data is absent (prints SKIP)
- 1: mismatch, parse error, a missing explicit path, or absent data with `NS4_REQUIRE_IMAGES=1`
"""

from __future__ import annotations

import argparse
import os
import re
import struct
import sys
import zipfile
from collections.abc import Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FW_DIR = ROOT / "target/fw_unpacked"
DEFAULT_NS4B = ROOT / ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"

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


#: Condition codes of the ARM instruction set.
EQ, NE = 0x0, 0x1
#: Instructions searched on each side of the constant's load.
WINDOW = 6


def words_of(code: bytes) -> list[int]:
    return [w for (w,) in struct.iter_unpack("<I", code[: len(code) & ~3])]


def literal_loads(words: list[int], value: int) -> Iterator[tuple[int, int]]:
    """(word index, destination register) of each PC-relative LDR that loads ``value``."""
    for i, w in enumerate(words):
        if (w & 0x0F7F_0000) != 0x051F_0000:  # LDR Rd, [pc, #+-imm12]
            continue
        offset = w & 0xFFF if w & (1 << 23) else -(w & 0xFFF)
        target = i + 2 + offset // 4
        if offset % 4 == 0 and 0 <= target < len(words) and words[target] == value:
            yield i, (w >> 12) & 15


def immediate(w: int) -> int:
    """The operand of a data-processing immediate instruction (8 bits rotated right)."""
    rot = ((w >> 8) & 15) * 2
    return (((w & 0xFF) >> rot) | ((w & 0xFF) << (32 - rot))) & 0xFFFF_FFFF


def is_mov_imm(w: int, cond: int) -> bool:
    return w >> 28 == cond and (w & 0x0FF0_0000) == 0x03A0_0000


def is_cmp_one(w: int) -> bool:
    return (w & 0x0FF0_0000) == 0x0350_0000 and immediate(w) == 1


def find_timer_irq(code: bytes) -> list[tuple[int, int]]:
    """(address, immediate) of each Timer0 TIM34 interrupt number.

    A site is a load of the Timer0 base with a compare against 1 before it and, after it, a
    conditional move pair (not equal, equal) into one register; the equal arm is TIM34.
    """
    words = words_of(code)
    results: list[tuple[int, int]] = []
    for i, _ in literal_loads(words, TIMER0_BASE):
        if not any(is_cmp_one(w) for w in words[max(0, i - WINDOW) : i]):
            continue
        after = words[i + 1 : i + 1 + WINDOW]
        other = {(w >> 12) & 15 for w in after if is_mov_imm(w, NE)}
        results += [
            (LOAD_BASE + 4 * (i + 1 + k), immediate(w))
            for k, w in enumerate(after)
            if is_mov_imm(w, EQ) and (w >> 12) & 15 in other
        ]
    return results


def find_piano_type_word_checks(code: bytes, word: int) -> list[int]:
    """Addresses of the loads of ``word`` whose register the next instruction compares."""
    words = words_of(code)
    return [
        LOAD_BASE + 4 * i
        for i, rd in literal_loads(words, word)
        if i + 1 < len(words)
        and (words[i + 1] & 0x0FF0_0FF0) == 0x0150_0000  # CMP Rn, Rm
        and rd in (words[i + 1] & 15, (words[i + 1] >> 16) & 15)
    ]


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


def check_cnsp(ns4b_path: Path, cnsp_offset: int) -> tuple[int, list[str]]:
    """(`.npno` entries, names of those that are not a CBIN with CNSP at ``cnsp_offset``)."""
    bad: list[str] = []
    with zipfile.ZipFile(ns4b_path) as z:
        names = [n for n in z.namelist() if n.endswith(".npno")]
        for name in names:
            with z.open(name) as f:
                head = f.read(max(cnsp_offset, 0) + 4)
            if head[:4] != b"CBIN" or head[cnsp_offset : cnsp_offset + 4] != b"CNSP":
                bad.append(name)
    return len(names), bad


def verify(
    *,
    fw_dir: Path,
    ns4b_path: Path | None,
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
    checks = find_piano_type_word_checks(bank0, piano_type_word)
    if not checks:
        errors.append(
            f"PIANO_TYPE_WORD mismatch in bank0_CODE.bin: rust={piano_type_word:#010x} "
            "is not loaded and compared"
        )
    else:
        print(
            f"PASS PIANO_TYPE_WORD (bank0_CODE.bin): {piano_type_word:#010x} "
            f"compared at {[hex(a) for a in checks]} (error 0)"
        )

    # 3. BACKUP_CNSP_OFFSET in the `.npno` entries of the factory backup
    if ns4b_path is not None:
        count, bad = check_cnsp(ns4b_path, backup_cnsp_offset)
        if count == 0 or bad:
            errors.append(
                f"BACKUP_CNSP_OFFSET mismatch in {ns4b_path.name}: {len(bad)} of {count} "
                f".npno entries lack CNSP at +{backup_cnsp_offset:#x}"
            )
        else:
            print(
                f"PASS BACKUP_CNSP_OFFSET ({ns4b_path.name}): all {count} .npno entries "
                f"have CNSP at +{backup_cnsp_offset:#x} (error 0)"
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


def default_fw_dir() -> Path:
    code = os.environ.get("NS4_ARM_CODE")
    return Path(code).parent if code else DEFAULT_FW_DIR


def default_ns4b() -> Path:
    return Path(os.environ.get("NS4_FACTORY_BACKUP") or DEFAULT_NS4B)


def firmware_files(fw_dir: Path) -> tuple[Path, Path]:
    return fw_dir / "bank0_CODE.bin", fw_dir / "bank1_CODE.bin"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--fw-dir", type=Path, help="Directory with bank0_CODE.bin and bank1_CODE.bin")
    ap.add_argument("--ns4b", type=Path, help="Path to OS v1.66 factory .ns4b backup")
    args = ap.parse_args(argv)

    explicit = list(firmware_files(args.fw_dir)) if args.fw_dir else []
    explicit += [args.ns4b] if args.ns4b else []
    if gone := [str(p) for p in explicit if not p.is_file()]:
        print(f"ERROR: required reference file(s) missing: {', '.join(gone)}", file=sys.stderr)
        return 1

    fw_dir = args.fw_dir or default_fw_dir()
    ns4b = args.ns4b or default_ns4b()
    required = os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1"
    missing = [str(p) for p in (*firmware_files(fw_dir), ns4b) if not p.is_file()]
    if missing:
        print(f"SKIP: local reference file(s) absent: {', '.join(missing)}")
    if not all(p.is_file() for p in firmware_files(fw_dir)):
        return int(required)

    try:
        errors = verify(fw_dir=fw_dir, ns4b_path=ns4b if ns4b.is_file() else None)
    except (OSError, ValueError, zipfile.BadZipFile) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    for e in errors:
        print(f"FAIL: {e}", file=sys.stderr)
    return int(bool(errors) or (required and bool(missing)))


if __name__ == "__main__":
    raise SystemExit(main())
