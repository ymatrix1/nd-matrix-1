#!/usr/bin/env python3
"""The String Res signal of the native engine against the LLE, on the same key and pedal scripts.

For each sound (a factory piano program, effects off) and scenario, both sides render three
scripts: everything, the held keys only, and the struck key only. The String Res signal is
`everything - held only - struck only`; its level in a window is given in dB under the struck
note's own level in the 180 ms after the strike. The LLE runs the real ARM and SHARC images
(`lle_engine_run --live-return`), so no expected value comes from the engine's own law. `spec`
is the cosine of the two signals' magnitude spectra (1: the same content).

    cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
    export NS4_WAVE_TABLES=<the user's OS update file>
    uv run python tools/lle_piano_resonance_compare.py --work W --lle-dir DIR \
        --backup BK.ns4b [--sounds "Astoria Grand,..."] [--scenarios strike-48-72,...]

`DIR` is the image directory of `docs/research/native-vs-lle-full-sound.md` s6. `W` holds
vendor-derived audio and programs: keep it out of the repository (D20, D128). Results:
`docs/research/piano-resonance-voices.md` s11.
"""

from __future__ import annotations

import argparse
import json
import math
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

import lle_full_census as census
import numpy as np
from dsm_partials import read_wav_any

#: ARM ticks per second of the LLE (`nord_tools::full_census::TICKS_PER_SECOND`, VERIFIED there).
TICKS_PER_SECOND = 24_000
#: Window after an event that is compared: 180 ms, as in the research note s10.
WINDOW = 4320
# Script times in ticks: the held keys, the strike, a release, the pedal down, the lift.
HELD_AT, STRIKE_AT, RELEASE_AT, PEDAL_AT, LIFT_AT = 1500, 9000, 13_500, 4000, 13_500
#: Gap between held keys struck one after the other.
HELD_GAP = 2400
VELOCITY = 90
#: Largest shift in samples between the struck-only render and the strike inside the others.
MAX_LAG = 64
PARTS = ("both", "held", "struck")
#: The extra script of a pedal scenario: the pedal alone, so its noise is counted once.
BASE = "base"

DEFAULT_SOUNDS = ("Astoria Grand", "White Grand", "Amber Upright", "Felt Upright")


@dataclass(frozen=True)
class Scenario:
    """Held keys, the struck key, and what happens after it."""

    name: str
    held: tuple[int, ...]
    struck: int
    #: `(tick, key)` releases after the strike, held or struck.
    releases: tuple[tuple[int, int], ...] = ()
    #: The damper pedal is down from `PEDAL_AT` to `LIFT_AT`.
    pedal: bool = False
    #: The held keys are struck together instead of one after the other.
    together: bool = False
    #: `(label, first tick)` of each compared window of `WINDOW` ticks.
    windows: tuple[tuple[str, int], ...] = (("strike", STRIKE_AT),)

    @property
    def ticks(self) -> int:
        return max(at for _, at in self.windows) + WINDOW + 200

    @property
    def parts(self) -> tuple[str, ...]:
        return (*PARTS, BASE) if self.pedal else PARTS

    def events(self, part: str) -> list[str]:
        """The script of `part` in the `lle_census_native --event` grammar, in time order."""
        out: list[tuple[int, str]] = []
        if part not in ("struck", BASE):
            for i, key in enumerate(self.held):
                at = HELD_AT + (0 if self.together else i * HELD_GAP)
                out.append((at, f"on:{key}:{VELOCITY}"))
        if part not in ("held", BASE):
            out.append((STRIKE_AT, f"on:{self.struck}:{VELOCITY}"))
        keys = {
            "both": {*self.held, self.struck},
            "held": set(self.held),
            "struck": {self.struck},
            BASE: set(),
        }
        out += [(at, f"off:{key}") for at, key in self.releases if key in keys[part]]
        if self.pedal:
            out += [(PEDAL_AT, "cc:64:127"), (LIFT_AT, "cc:64:0")]
        return [f"{at}:{e}" for at, e in sorted(out, key=lambda x: x[0])]


AFTER = RELEASE_AT + 3600
SCENARIOS = (
    Scenario("strike-48-72", (48,), 72),
    Scenario("strike-48-60", (48,), 60),
    Scenario("strike-55-67", (55,), 67),
    Scenario(
        "release-held",
        (48,),
        72,
        releases=((RELEASE_AT, 48),),
        windows=(("strike", STRIKE_AT), ("released", AFTER)),
    ),
    Scenario(
        "release-one-of-two",
        (48, 36),
        60,
        releases=((RELEASE_AT, 36),),
        windows=(("strike", STRIKE_AT), ("released", AFTER)),
    ),
    Scenario(
        "release-struck",
        (48,),
        72,
        releases=((RELEASE_AT, 72),),
        windows=(("strike", STRIKE_AT), ("released", AFTER)),
    ),
    Scenario("lift", (48,), 72, pedal=True, windows=(("lifted", LIFT_AT),)),
    Scenario(
        "lift-after-release",
        (48,),
        72,
        releases=((11_000, 48), (11_500, 72)),
        pedal=True,
        windows=(("lifted", LIFT_AT),),
    ),
    Scenario("chord-together", (48, 52, 55), 72, together=True),
    Scenario("chord-rolled", (48, 52, 55), 72),
)


def stem(scenario: str, part: str, side: str) -> str:
    """Tag of one render: `side` is `lle`, `on` or `off` (the native String Res voices)."""
    return f".{scenario}.{part}.{side}"


def native_flags(side: str) -> list[str]:
    return ["--firmware-piano-resonance-voices"] if side == "on" else []


def native_render(
    exe: Path, backup: Path, work: Path, only: Path, sc: Scenario, part: str, side: str
) -> None:
    cmd = census.native_command(exe, backup, work, 4, only, sc.events(part))
    cmd[cmd.index("--ticks") + 1] = str(sc.ticks)
    cmd += ["--tag", stem(sc.name, part, side), *native_flags(side)]
    subprocess.run(cmd, check=True, capture_output=True, text=True)


def read(path: Path) -> np.ndarray:
    """Mono mix of a render."""
    x = np.asarray(read_wav_any(path)[1], dtype=float)
    return x.mean(axis=1) if x.ndim == 2 else x


def frame(tick: int) -> int:
    return round(tick / TICKS_PER_SECOND * 43_402.343_75)


def best_lag(x: np.ndarray, ref: np.ndarray, lo: int, hi: int) -> int:
    """The shift of `ref` (samples) that leaves the least energy of `x - ref` in `lo..hi`."""
    lags = range(-MAX_LAG, MAX_LAG + 1)
    return min(lags, key=lambda d: float(np.sum((x[lo:hi] - np.roll(ref, d)[lo:hi]) ** 2)))


def signal(
    both: np.ndarray, held: np.ndarray, struck: np.ndarray, strike: int, base: np.ndarray | None
) -> np.ndarray:
    """`both - held - struck (+ base)`, the struck-only part shifted by its best whole lag."""
    n = min(len(both), len(held), len(struck), *([] if base is None else [len(base)]))
    if base is not None:
        struck = struck[:n] - base[:n]
    rest = both[:n] - held[:n]
    lo, hi = frame(strike), min(frame(strike + WINDOW), n)
    return rest - np.roll(struck[:n], best_lag(rest, struck[:n], lo, hi))


def rms(x: np.ndarray) -> float:
    return float(np.sqrt(np.mean(x * x))) if len(x) else 0.0


def under(x: np.ndarray, ref: float) -> float:
    """Level of `x` in dB against `ref`; silence reads -200."""
    return 20 * math.log10(max(rms(x), 1e-10 * ref) / ref)


def spectrum_cosine(a: np.ndarray, b: np.ndarray) -> float:
    """Cosine of the magnitude spectra of two signals; 0 when one is silent."""
    w = np.hanning(len(a))
    x, y = np.abs(np.fft.rfft(a * w, 1 << 15)), np.abs(np.fft.rfft(b * w, 1 << 15))
    norm = float(np.linalg.norm(x) * np.linalg.norm(y))
    return float(x @ y) / norm if norm > 0 else 0.0


def measure_scenario(renders: dict[tuple[str, str], np.ndarray], sc: Scenario) -> list[dict]:
    """One row per window from the renders keyed `(side, part)`."""
    residue, reference = {}, {}
    for side in ("lle", "on", "off"):
        struck = renders[side, "struck"]
        base = renders.get((side, BASE))
        both, held = renders[side, "both"], renders[side, "held"]
        residue[side] = signal(both, held, struck, STRIKE_AT, base)
        reference[side] = rms(struck[frame(STRIKE_AT) : frame(STRIKE_AT + WINDOW)])
    rows = []
    for label, at in sc.windows:
        lo, hi = frame(at), frame(at + WINDOW)
        cut = {s: residue[s][lo:hi] for s in residue}
        row = {"scenario": sc.name, "window": label}
        for side in ("lle", "on", "off"):
            row[side] = round(under(cut[side], reference[side]), 1)
        n = min(len(cut["lle"]), len(cut["on"]))
        row["spec"] = round(spectrum_cosine(cut["lle"][:n], cut["on"][:n]), 2)
        rows.append(row)
    return rows


def pick_rows(index: Path, sounds: list[str]) -> list[dict]:
    """The rows of one `lle_census_native` index, in the order of `sounds`."""
    lines = index.read_text().splitlines()
    rows = {Path(r["entry"]).stem: r for r in map(json.loads, filter(str.strip, lines))}
    missing = [s for s in sounds if s not in rows]
    if missing:
        raise SystemExit(f"no factory program {', '.join(missing)}")
    return [rows[s] for s in sounds]


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local images
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--backup", type=Path, required=True)
    ap.add_argument("--release-dir", type=Path, default=Path("target/release"))
    ap.add_argument("--sounds", default=",".join(DEFAULT_SOUNDS))
    ap.add_argument("--scenarios", default=",".join(s.name for s in SCENARIOS))
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--out", type=Path, help="write the rows as JSON")
    ns = ap.parse_args(argv)
    sounds = ns.sounds.split(",")
    picked = [s for s in SCENARIOS if s.name in ns.scenarios.split(",")]
    exe = ".exe" if sys.platform == "win32" else ""
    native = ns.release_dir / f"lle_census_native{exe}"
    runner = (ns.release_dir / f"lle_engine_run{exe}").resolve()
    ns.work.mkdir(parents=True, exist_ok=True)
    only = ns.work / "programs.txt"
    bank = subprocess.run(
        [sys.executable, "-I", "-c", LIST_PROGRAMS, str(ns.backup)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.splitlines()
    only.write_text("".join(f"{e}\n" for e in bank if Path(e).stem in sounds))
    for sc in picked:
        for part in sc.parts:
            for side in ("on", "off"):
                native_render(native, ns.backup, ns.work, only, sc, part, side)
    rows = pick_rows(ns.work / f"index{stem(picked[0].name, 'both', 'on')}.jsonl", sounds)
    census.claim_work(ns.work, census.oracle_stamp(ns.lle_dir, runner))

    def oracle(job: tuple[dict, Scenario, str]) -> None:
        row, sc, part = job
        tag = stem(sc.name, part, "lle")
        if census.done(ns.work, row["slug"], "dry" + tag):
            return
        extra = ("--ticks", str(sc.ticks))
        got = census.run_oracle(
            ns.work, ns.lle_dir, runner, row, "dry", tag, sc.events(part), extra
        )
        print(f"{row['slug']}{tag}: rc {got['rc']} in {got['seconds']} s", flush=True)

    with ThreadPoolExecutor(ns.jobs) as pool:
        list(pool.map(oracle, [(r, s, p) for r in rows for s in picked for p in s.parts]))
    table = []
    for row in rows:
        for sc in picked:
            renders = {
                (side, part): read(
                    census.paths(ns.work, row["slug"], "dry" + stem(sc.name, part, side))[0]
                    if side == "lle"
                    else ns.work / "native" / f"{row['slug']}.dry{stem(sc.name, part, side)}.wav"
                )
                for side in ("lle", "on", "off")
                for part in sc.parts
            }
            for got in measure_scenario(renders, sc):
                table.append({"sound": Path(row["entry"]).stem, **got})
    print("| Sound | Scenario | Window | LLE | Voices on | Voices off | spec |")
    print("|---|---|---|---:|---:|---:|---:|")
    for r in table:
        print(
            f"| {r['sound']} | {r['scenario']} | {r['window']} | {r['lle']} "
            f"| {r['on']} | {r['off']} | {r['spec']} |"
        )
    if ns.out:
        ns.out.write_text(json.dumps(table, indent=1) + "\n")
    return 0


#: Lists the program entries of a backup (a zip archive), in an isolated interpreter.
LIST_PROGRAMS = (
    "import sys, zipfile\n"
    "for n in zipfile.ZipFile(sys.argv[1]).namelist():\n"
    "    if n.endswith('.ns4p'):\n"
    "        print(n)\n"
)


if __name__ == "__main__":
    sys.exit(main())
