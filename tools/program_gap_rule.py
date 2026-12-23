"""The rule type of the feature gap census (`program_gaps.py`).

A rule names one program feature that the default render still handles with an assumption or not
at all. `test` reads the decoded context of one unit (a sounding layer or its FX block).
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass

ASSUMED = "assumed"
UNMODELLED = "unmodelled"
MORPH_SOURCES = ("wheel", "aftertouch", "ctrl_pedal")


@dataclass(frozen=True)
class Rule:
    """One feature: `status` is `ASSUMED` or `UNMODELLED`, `ref` names the evidence and
    `optin` the default-off switch that already ports the behaviour (empty: none)."""

    key: str
    status: str
    label: str
    ref: str
    test: Callable[[dict], bool]
    optin: str = ""


def morphed(morph: dict | None) -> bool:
    """True when any controller moves the destination."""
    return any(abs((morph or {}).get(k, 0.0)) >= 1e-4 for k in MORPH_SOURCES)
