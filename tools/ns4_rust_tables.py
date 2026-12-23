"""The displayed-value tables of the Rust preset decoder, read from its source.

The Rust crate is the only home of these tables (provenance in its doc comments); reading them
here keeps the Python tools from holding a second copy that can drift.
"""

from __future__ import annotations

import re
from functools import cache
from pathlib import Path

SRC = Path(__file__).resolve().parents[1] / "crates" / "nord-core" / "src"


@cache
def table(path: str, name: str) -> tuple[float, ...]:
    """The numbers of `const NAME: [..; N] = [..];` in `crates/nord-core/src/<path>`."""
    text = (SRC / path).read_text(encoding="utf-8")
    found = re.search(rf"const {name}: \[[^\]]*\] = \[(.*?)\];", text, re.S)
    if not found:
        raise ValueError(f"{name} not found in {path}")
    body = re.sub(r"//[^\n]*", "", found.group(1))
    return tuple(float(x) for x in re.findall(r"[0-9]+(?:\.[0-9]+)?", body))
