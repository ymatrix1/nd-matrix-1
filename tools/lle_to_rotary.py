"""To Rotary loop of the piano oracle in the full-sound census (`lle_full_census.py`).

A piano-only program with a piano layer on the amp type "To Rotary" is silent with effects on
without a Leslie. By default the census loads PNO beside SMP and FX and passes
`lle_engine_run --fx-to-rotary` for those programs (`docs/research/lle-piano-to-rotary.md`);
`NS4_LLE_TO_ROTARY=0` opts out. Every other program is not affected. The wire from the FX bus to
PNO core 1 is ASSUMED (the board is not in the images).
"""

from __future__ import annotations

import os

import lle_switches

ENV = "NS4_LLE_TO_ROTARY"
#: The flag `lle_census_native` writes to the index for such a program.
LIMIT = "piano_to_rotary"
#: PNO runs the Leslie and returns it through core 2. ORG only lends its L2 descriptor tables to
#: the strip plan: no core of it is loaded.
CHIPS: dict[str, tuple[int, ...]] = {"PNO": (1, 2), "ORG": ()}
OPTION = "--fx-to-rotary"


def enabled() -> bool:
    return lle_switches.switched_on(os.environ.get(ENV, ""))


def wanted(row: dict) -> bool:
    """Whether the loop applies to the program of `row`."""
    return enabled() and row["engines"] == ["piano"] and LIMIT in row.get("oracle_limits", [])


def chips(row: dict) -> dict[str, tuple[int, ...]]:
    """Chips the loop adds to the program's run."""
    return dict(CHIPS) if wanted(row) else {}


def options(row: dict) -> list[str]:
    """`lle_engine_run` options the loop adds."""
    return [OPTION] if wanted(row) else []
