"""Opt-in To Rotary loop of the piano oracle in the full-sound census (`lle_full_census.py`).

A piano-only program with a piano layer on the amp type "To Rotary" is silent with effects on: the
piano configuration loads no Leslie. `NS4_LLE_TO_ROTARY=1` loads PNO beside SMP and FX and passes
`lle_engine_run --fx-to-rotary` for those programs
(`docs/research/lle-piano-to-rotary.md`). Every other program, and every run without the variable,
is configured as before.
"""

from __future__ import annotations

import os

ENV = "NS4_LLE_TO_ROTARY"
#: The flag `lle_census_native` writes to the index for such a program.
LIMIT = "piano_to_rotary"
#: PNO runs the Leslie and returns it through core 2. ORG only lends its L2 descriptor tables to
#: the strip plan: no core of it is loaded.
CHIPS: dict[str, tuple[int, ...]] = {"PNO": (1, 2), "ORG": ()}
OPTION = "--fx-to-rotary"


def enabled() -> bool:
    return os.environ.get(ENV, "") not in ("", "0")


def wanted(row: dict) -> bool:
    """Whether the loop applies to the program of `row`."""
    return enabled() and row["engines"] == ["piano"] and LIMIT in row.get("oracle_limits", [])


def chips(row: dict) -> dict[str, tuple[int, ...]]:
    """Chips the loop adds to the program's run."""
    return dict(CHIPS) if wanted(row) else {}


def options(row: dict) -> list[str]:
    """`lle_engine_run` options the loop adds."""
    return [OPTION] if wanted(row) else []
