"""The SHARC execution tier the LLE oracle tools pass to `lle_engine_run` and `lle_golden`.

The default is `uop`, which gives the same digest, WAVs, message dumps and golden pins as the
interpreter and is faster (`docs/research/lle-oracle-speed.md`). The ARM tier is left at
`baseline`: `sb` and `sb-native` showed no gain there. Set `NS4_ORACLE_SHARC_TIER=interp` to
render on the reference interpreter, for example to cross-check a result.

The binaries keep `interp` as their own default, and `lle_sensitivity.py` does not use this: it
mutates source, and a mutation in the interpreter must reach the run.
"""

from __future__ import annotations

import os
from collections.abc import Mapping
from pathlib import Path

ENV = "NS4_ORACLE_SHARC_TIER"
#: VERIFIED: `uop` output is identical to `interp` on the runs listed in
#: `docs/research/lle-oracle-speed.md` s3 (v1.66, those programs and options; not every input).
DEFAULT = "uop"


#: The reference tier, and the tier of a result saved without one (everything rendered before
#: this module existed).
REFERENCE = "interp"


def tier(env: Mapping[str, str] | None = None) -> str:
    """The tier the oracle runs on now."""
    return (os.environ if env is None else env).get(ENV) or DEFAULT


def flags(env: Mapping[str, str] | None = None) -> list[str]:
    """`--sharc-tier NAME` for one oracle command; the binary rejects an unknown name."""
    return ["--sharc-tier", tier(env)]


def done_text() -> str:
    """Content of a done marker: it names the tier, so a resume on another one renders again."""
    return f"ok {tier()}\n"


def reusable(recorded: str) -> bool:
    """A render of the reference serves any tier; another one only its own tier."""
    return recorded in (REFERENCE, tier())


def marker_current(marker: Path) -> bool:
    """Whether `marker` exists and its job may be skipped on the tier asked for now."""
    if not marker.exists():
        return False
    words = marker.read_text().split()
    return reusable(words[1] if len(words) > 1 else REFERENCE)


def record_current(record: Mapping[str, object]) -> bool:
    """The same for a saved JSON result with an optional `sharc_tier` key."""
    return reusable(str(record.get("sharc_tier", REFERENCE)))
