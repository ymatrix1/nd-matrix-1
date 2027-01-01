#!/usr/bin/env python3
"""The chip cutoff factor and envelope law, alone and together, against a census.

`lle_census_variants.py` renders one switch at a time; these two only match the LLE as a pair
(beans `ns4-dowg`, `ns4-o000`, `ns4-fcg1`, D1743). Same arguments and CSV as that tool:

    uv run python tools/synth_filter_variants.py --work W --backup BK.ns4b --out X.csv

`base_*` columns are the default, `new_*` the variant. `W` is a finished `lle_full_census.py` work
directory and holds vendor-derived audio: keep it out of the repository (D20).
"""

from __future__ import annotations

import sys

import lle_census_variants as cv

# The default cutoff path (D2160) overrides both switches, so each variant opts out of it first.
LEGACY = ["--legacy-synth-fw-cutoff"]
LAW = ["--synth-filter-law", "1.0"]
ENV = ["--synth-fw-env-law"]
VARIANTS: dict[str, list[str]] = {
    "synth-filter-law": LEGACY + LAW,
    "synth-env-law-only": LEGACY + ENV,
    "synth-filter-law-and-env": LEGACY + LAW + ENV,
}


def main(argv: list[str] | None = None) -> int:
    cv.SWITCHES |= VARIANTS
    args = list(sys.argv[1:] if argv is None else argv)
    for name in VARIANTS:
        args += ["--only", name]
    return cv.main(args)


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
