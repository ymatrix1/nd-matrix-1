"""Verify Wave 21 provenance promotions in ``crates/nord-core``.

Checks:
1. ``crates/nord-core/src/fx/amp_eq.rs``: parses the cited ``LP24`` / ``HP24`` offsets
   and the Amp Type string-table start offset directly from the ``VERIFIED:`` comment
   (no duplicated offset literals in Python) and verifies the NUL-terminated ASCII
   names in OS v1.66 ``bank0_CODE.bin``.

Zero firmware bytes, tables, or disassembly are stored in this script (D20/D128).
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AMP_EQ_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "amp_eq.rs"
DEFAULT_BANK0_CODE = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"


def parse_amp_eq_filter_name_offsets(
    amp_eq_path: Path = AMP_EQ_RS,
) -> tuple[str, int, str, int, int]:
    """Parse ``(name_a, off_a, name_b, off_b, table_start)`` from ``amp_eq.rs``."""
    src = amp_eq_path.read_text(encoding="utf-8")
    m = re.search(
        r"VERIFIED:\s*NUL-terminated\s+names\s+`([A-Z0-9]+)`/`([A-Z0-9]+)`\s+"
        r"in\s+OS\s+v1\.66\s+//\s*`bank0_CODE\.bin`\s+at\s+offsets\s+"
        r"`(0x[0-9a-fA-F]+)`\s*/\s*`(0x[0-9a-fA-F]+)`\s*"
        r"\(within\s+the\s+Amp\s+Type\s+string\s+table\s+//\s*starting\s+at\s+"
        r"`(0x[0-9a-fA-F]+)`",
        src,
    )
    if not m:
        raise ValueError(f"VERIFIED LP24/HP24 offset citation not found in {amp_eq_path}")
    return (
        m.group(1),
        int(m.group(3), 16),
        m.group(2),
        int(m.group(4), 16),
        int(m.group(5), 16),
    )


def verify_amp_eq_names(bank0_data: bytes, amp_eq_path: Path = AMP_EQ_RS) -> list[str]:
    """Return a list of error strings (empty on success)."""
    name_a, off_a, name_b, off_b, table_start = parse_amp_eq_filter_name_offsets(amp_eq_path)
    errors: list[str] = []

    if table_start >= len(bank0_data):
        errors.append(f"table_start 0x{table_start:x} out of bounds (len=0x{len(bank0_data):x})")
        return errors

    for name, off in ((name_a, off_a), (name_b, off_b)):
        expected = name.encode("ascii") + b"\x00"
        end = off + len(expected)
        if off < table_start:
            errors.append(f"{name} offset 0x{off:x} precedes table_start 0x{table_start:x}")
            continue
        if end > len(bank0_data):
            errors.append(f"{name} offset 0x{off:x} out of bounds (len=0x{len(bank0_data):x})")
            continue
        got = bank0_data[off:end]
        if got != expected:
            errors.append(f"{name} at 0x{off:x}: expected {expected!r}, got {got!r}")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bank0-code",
        type=Path,
        default=None,
        help="Path to unpacked OS v1.66 bank0_CODE.bin",
    )
    parser.add_argument(
        "--amp-eq",
        type=Path,
        default=AMP_EQ_RS,
        help="Path to crates/nord-core/src/fx/amp_eq.rs",
    )
    args = parser.parse_args(argv)

    explicit = args.bank0_code is not None
    bank0_path = args.bank0_code if explicit else DEFAULT_BANK0_CODE
    if not bank0_path.is_file():
        if explicit:
            print(f"ERROR: missing --bank0-code file: {bank0_path}", file=sys.stderr)
            return 1
        print(f"SKIP: {bank0_path} not present")
        return 0

    bank0_data = bank0_path.read_bytes()
    errors = verify_amp_eq_names(bank0_data, args.amp_eq)
    if errors:
        for err in errors:
            print(f"FAIL: {err}", file=sys.stderr)
        return 1

    name_a, off_a, name_b, off_b, table_start = parse_amp_eq_filter_name_offsets(args.amp_eq)
    print(
        f"PASS: amp_eq.rs {name_a}@0x{off_a:x}, {name_b}@0x{off_b:x} "
        f"(table@0x{table_start:x}) verified in {bank0_path.name}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
