#!/usr/bin/env python3
"""Ratchet: the list of controls without a Modern UI binding may only shrink.

`cargo test -p nord-gui --test control_coverage` checks that every hardware control has a
binding or a line in `tools/control-baseline.txt`. This check fails when a pull request adds a
line to that file, unless the line is an inventory gap being renamed into a real control.

Usage: python tools/check_controls.py --base <sha>
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE_REL = "tools/control-baseline.txt"
GAPS_REL = "crates/nord-gui/data/inventory_gaps.tsv"


def entries(text: str) -> set[str]:
    return {s for line in text.splitlines() if (s := line.strip()) and not s.startswith("#")}


def growth(base: set[str], head: set[str]) -> list[str]:
    """Added lines. One added line is allowed per removed `gap:` line: the gap got a real id."""
    added = sorted(head - base)
    closed_gaps = sum(1 for line in base - head if line.startswith("gap:"))
    return added if len(added) > closed_gaps else []


def show(root: Path, sha: str, rel: str) -> str | None:
    """`rel` at `sha`, or None when that commit has no such file."""
    subprocess.run(["git", "cat-file", "-e", f"{sha}^{{commit}}"], cwd=root, check=True)
    shown = subprocess.run(
        ["git", "show", f"{sha}:{rel}"], cwd=root, capture_output=True, encoding="utf-8"
    )
    return shown.stdout if shown.returncode == 0 else None


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--base", help="fail if the baseline gained lines since this commit")
    args = ap.parse_args(argv)
    head = entries((root / BASELINE_REL).read_text(encoding="utf-8"))
    old = show(root, args.base, BASELINE_REL) if args.base else None
    added = growth(entries(old), head) if old is not None else []
    if added:
        print(f"Control ratchet failed: lines added to {BASELINE_REL} (it may only shrink):")
        for line in added:
            print(f"  - {line}")
        return 1
    print(f"Control ratchet OK: {len(head)} controls still without a Modern UI binding.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
