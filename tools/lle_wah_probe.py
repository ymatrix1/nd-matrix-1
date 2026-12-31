#!/usr/bin/env python3
"""Probe what the LLE's piano envelope wah (`kFx1Type` 6, 7) hears on its input bus (D1621).

The A-WAH routine leaves the energy of its last input block in the context word `c[-4]`. This
tool runs `lle_engine_run` on programs of a `lle_full_census.py` work directory, reads that word
for both piano layers after every ARM tick and prints its peak in four oracle configurations:
the FX cores at the firmware pass rate or at half of it (`NS4_LLE_FX_FW_RATE=0`, the default
before D1742), each with the SMP post stage as the firmware runs it or bypassed (the gate
stand-in D1621 measured with). Results: `docs/research/wah-input-level.md`.

    cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
    uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --only-file L
    uv run python tools/lle_wah_probe.py --work W --lle-dir DIR Bank_A__Classic_Wah_Clav

`W` and `DIR` hold vendor-derived files: keep them out of the repository (D20, D128).
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import lle_full_census as fc
import lle_tiers

#: EMPIRICAL: A-WAH stage context of piano layer A and B on FX core 1, read once from the stage
#: records the ARM links on `Classic Wah Clav` (routine `0x12480F`, input `0xC0470` / `0xC0478`),
#: OS v1.66. This tool probes these fixed addresses and does not read the records itself.
CONTEXT = {"A": 0xC1946, "B": 0xC196C}
#: The envelope word, `c[-4]` of the routine (`crates/nord-core/src/fx/fw_awah.rs`).
ENVELOPE_OFFSET = -4
#: The four post stage gate words (`docs/research/smp-gate-job.md`).
GATES = (0x9403E, 0x94042, 0x94046, 0x9404A)
GATE_TICK = 1000
CONFIGS = ("firmware", "firmware-bypass", "half", "half-bypass")


def envelope_address(layer: str) -> int:
    return CONTEXT[layer] + ENVELOPE_OFFSET


def probe_options(config: str) -> list[str]:
    """`lle_engine_run` options of one configuration, after the census options."""
    args = []
    for layer in CONTEXT:
        args += ["--probe", f"fx1:0x{envelope_address(layer):X}:1"]
    if config.endswith("-bypass"):
        for word in GATES:
            args += ["--dsp-message", f"{GATE_TICK}:1:4:0x{word:X}:0x3F800000"]
    return args


def probe_env(config: str, base: dict[str, str]) -> dict[str, str]:
    env = dict(base)
    if config.startswith("half"):
        env["NS4_LLE_FX_FW_RATE"] = "0"
        env["NS4_LLE_PRU_DELAY"] = "0"
    if config.endswith("-bypass"):
        env["NS4_LLE_IIR_ACCEL"] = "0"
    return env


def parse_peaks(stdout: str) -> dict[str, float]:
    """Layer to envelope peak from the `probe` lines of a run."""
    peaks = {}
    for layer in CONTEXT:
        pattern = rf"probe fx1:0x{envelope_address(layer):x}\+1: peak ([0-9.]+)"
        found = re.search(pattern, stdout)
        if found:
            peaks[layer] = float(found[1])
    return peaks


def run_config(work: Path, lle_dir: Path, exe: Path, row: dict, config: str) -> dict[str, float]:
    """One oracle run of the census `wet` options plus the probes."""
    with tempfile.TemporaryDirectory(prefix="ns4-wah-") as tmp:
        world = Path(tmp) / "world"
        fc.build_world(world, lle_dir, row, "wet")
        cmd = [str(exe), "--dir", str(world), "--wav", str(Path(tmp) / "out.wav")]
        cmd += [*fc.oracle_config(row, "wet"), *lle_tiers.flags(), *probe_options(config)]
        env = probe_env(config, fc.oracle_env(row, dict(os.environ)))
        r = subprocess.run(
            cmd, capture_output=True, text=True, timeout=fc.TIMEOUT_S, check=False, env=env
        )
    peaks = parse_peaks(r.stdout)
    if r.returncode != 0 or len(peaks) != len(CONTEXT):
        raise SystemExit(f"{row['slug']} {config}: rc {r.returncode}\n{r.stderr[-600:]}")
    return peaks


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("slugs", nargs="+", help="program slugs of the census index")
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--exe", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    rows = {row["slug"]: row for row in fc.load_index(ns.work)}
    unknown = [s for s in ns.slugs if s not in rows]
    if unknown:
        raise SystemExit(f"not in {ns.work}: {', '.join(unknown)}")
    print("slug,config,envelope_a,envelope_b")
    for slug in ns.slugs:
        for config in CONFIGS:
            p = run_config(ns.work, ns.lle_dir.resolve(), ns.exe.resolve(), rows[slug], config)
            print(f"{slug},{config},{p['A']:.6f},{p['B']:.6f}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
