#!/usr/bin/env python3
"""How many core render processes fit in memory: `score.py` caps `--jobs` with it.

A core render holds its decoded sounds (up to several GB for two pianos), so one job per core does
not fit on a small machine.
"""

from __future__ import annotations

from pathlib import Path

#: EMPIRICAL (v1.66 bank, `/usr/bin/time` style peak RSS): `lle_census_native` took 3.2 to 3.6 GB
#: with one job over 16 and 64 programs, 11.7 GB with four jobs over 16.
NATIVE_GB = 4.0
#: EMPIRICAL: `program_sweep` over 16 programs peaked at 5.6 GB; three chunks of 8 at once ran out
#: of 15 GB.
SWEEP_GB = 7.0


def available_gb(meminfo: Path = Path("/proc/meminfo")) -> float | None:
    """`MemAvailable` in GB, None where it cannot be read."""
    try:
        for line in meminfo.read_text().splitlines():
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) / 1024**2
    except (OSError, ValueError, IndexError):
        pass
    return None


def fit(jobs: int, gb_each: float, available: float | None) -> int:
    """`jobs`, lowered to what `available` GB hold, at least 1."""
    if available is None:
        return jobs
    return max(1, min(jobs, int(available // gb_each)))
