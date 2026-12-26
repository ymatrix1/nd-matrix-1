#!/usr/bin/env python3
"""What each stored `kSmpDynamic` value does to a sounding SAMPLES voice, asked of the LLE.

Takes single layer cases of `sample_pitch_native`, turns amp velocity (3) and filter velocity on,
loads the sample's `\\0sty` tables (`--sample-sty`) and plays key 60 at velocity 30 and 127 with
`kSmpDynamic` 0 to 3. On PNO core 2 it reads the No Dyn word (`DM(0xC15BB)`), the voice's fields
from the sample (`DM(0xE06E9 .. 0xE06F0)`), the program's amp velocity (`DM(0xC10B4)`) and filter
velocity (`DM(0xC2723)`). See `docs/research/sample-style-chunk.md`.

    python tools/sample_dyn_check.py NATIVE/cases.jsonl LLE_DIR --cases 6

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import re
import subprocess
import tempfile
from collections.abc import Mapping, Sequence
from pathlib import Path

import lle_tiers
import sample_follow_check as sfc
import sample_loop_check as slc
import sample_pitch_census as spc

VALUES = (0, 1, 2, 3)
# stored values whose No Dyn word is full scale
NO_DYN = (1, 2)
VELOCITIES = (30, 127)
TICKS = 2600
# name: (DM word of PNO core 2, words)
PROBES = {"flag": (0xC15BB, 1), "sample": (0xE06E9, 8), "amp": (0xC10B4, 1), "filter": (0xC2723, 1)}
FLAG = {False: "00000000", True: "7fffffff"}


def probed(stdout: str) -> dict[str, str]:
    """The last words of each probe, by name."""
    out = {}
    for name, (address, words) in PROBES.items():
        found = re.search(rf"probe pno2:{address:#x}\+{words}: .*last \[([^\]]*)\]", stdout)
        if found is None:
            raise RuntimeError(f"no probe of {name} in the run")
        out[name] = found.group(1)
    return out


def exercised(runs: Mapping[tuple[int, int], Mapping[str, str]]) -> bool:
    """Both program velocities follow the key in the Natural runs."""
    soft, hard = ((0, v) for v in VELOCITIES)
    return all(runs[soft][name] != runs[hard][name] for name in ("amp", "filter"))


def problems(runs: Mapping[tuple[int, int], Mapping[str, str]]) -> list[str]:
    """What differs from the rule, `runs` by `(kSmpDynamic, velocity)`."""
    hard = VELOCITIES[1]
    found = set()
    for (value, velocity), run in runs.items():
        natural = runs[0, velocity]
        if run["flag"] != FLAG[value in NO_DYN]:
            found.add(f"value {value}: No Dyn word {run['flag']}")
        # No Dyn: the sample's fields are the Natural ones of velocity 127
        want = runs[0, hard]["sample"] if value in NO_DYN else natural["sample"]
        if run["sample"] != want:
            found.add(f"value {value}: sample fields")
        for name in ("amp", "filter"):
            if run[name] != natural[name]:
                found.add(f"value {value}: {name} velocity")
    return sorted(found)


def play(binary: Path, lle_dir: Path, case: dict, program: bytes, velocity: int) -> dict[str, str]:
    """One note."""
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / Path(case["program"]).name
        path.write_bytes(program)
        image = spc.image_dir(lle_dir, Path(tmp) / "img", path)
        cmd = [str(binary), "--dir", str(image), "--ticks", str(TICKS), "--runs", "1"]
        cmd += ["--keep-boot-ports", "--volume", "127", "--master-clock"]
        cmd += ["--sample", str(case["sample"]), "--sample-sty"]
        cmd += ["--note-on", f"2000:60:{velocity}", *lle_tiers.flags()]
        for address, words in PROBES.values():
            cmd += ["--probe", f"pno2:{address:#x}:{words}"]
        done = subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=True)
        return probed(done.stdout)


def check(binary: Path, lle_dir: Path, case: dict) -> str:
    base = Path(case["program"]).read_bytes()
    programs = {d: sfc.patch(base, dynamics=d, ampvel=3, fvel=1, fon=1) for d in VALUES}
    runs = {(d, v): play(binary, lle_dir, case, programs[d], v) for d in VALUES for v in VELOCITIES}
    if not exercised(runs):
        return f"{case['slug']}: skipped, the program velocities do not follow the key"
    follows = runs[0, VELOCITIES[0]]["sample"] != runs[0, VELOCITIES[1]]["sample"]
    fields = "follow the velocity" if follows else "are flat"
    verdict = "; ".join(problems(runs)) or "ok"
    return f"{case['slug']}: {verdict}; sample fields {fields}"


def main(argv: Sequence[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--cases", dest="count", type=int, default=6, metavar="N")
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    sfc.FIELDS["dynamics"] = slc.DYNAMICS
    sfc.FIELDS.update(slc.VELOCITY_ON)
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    chosen = [case for case in cases if slc.single_layer(case)][: ns.count]
    with cf.ThreadPoolExecutor(4) as pool:
        lines = list(pool.map(lambda c: check(ns.binary, ns.lle_dir, c), chosen))
    skipped = sum(": skipped" in line for line in lines)
    failed = len(lines) - skipped - sum(": ok;" in line for line in lines)
    print("\n".join(lines))
    checked = len(lines) - skipped
    print(f"{failed} of {checked} cases not as predicted, {skipped} skipped")
    # a run that checked nothing is not a pass
    return int(bool(failed) or not checked)


if __name__ == "__main__":
    raise SystemExit(main())
