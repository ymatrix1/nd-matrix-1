#!/usr/bin/env python3
"""Full-sound census of the native engine against the LLE oracle over the factory programs.

One held note (MIDI 60, velocity 100) per program, the same tick times on both sides, effects on
(`wet`) and every effect off (`dry`). The oracle runs the real ARM and SHARC images through
`lle_engine_run`; the native side is `lle_census_native`. Measurement and ranking are in
`lle_census_metrics.py`, method and results in `docs/research/native-vs-lle-full-sound.md`.

    cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
    uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b [--jobs 4]
    uv run python tools/lle_census_metrics.py measure --work W --out docs/research/data/X.csv

`DIR` holds the chip images (`FX/ PNO/ ORG/ SY/ SMP/`) and `arm/{bank0_*,eeprom.bin}` (see the
research note for the commands). Finished runs are skipped, so an interrupted census resumes.
`W` holds vendor-derived programs, sounds, EEPROM images and audio: keep it out of the
repository (D20, D128).

Oracle configuration per program (`oracle_config`, always with `ORACLE_ENV` for the Leslie):

- every program: the firmware routing (`--fx-routing firmware`), chips PNO, ORG and FX, plus SY
  for a sample layer. A program with a piano also boots chip SMP and binds its piano: it plays
  through the SMP post stage, where `lle_engine_run` runs the sample DSP's IIR accelerator
  (`docs/research/lle-piano-post-stage.md` s2).
- a piano-only "To Rotary" program: the assumed routing with the piano chip read at its layer bus
  (`--smp-bus-tap`, a unity stand-in), chips SMP, FX and PNO with the Leslie, because the firmware
  routing has no rotary bus (`lle_to_rotary.py`; `NS4_LLE_TO_ROTARY=0` opts out).
- every run: `lle_engine_run` answers the ARM's DSP reads from the running cores by default
  (`NS4_LLE_LIVE_RETURN=0` opts out), so the piano key-up follows the SMP voice meters
  (`docs/research/lle-live-return-piano-keyup.md`); piano runs also pass `--live-return`, which
  fails the run if the layer cannot apply.
- `--piano-bus-tap` (opt-in, the configuration before the post stage): piano-only programs are read
  at the layer bus, and a mixed program carries no piano, so it is compared with the native render
  without its piano (`*-np.wav`).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_switches
import lle_tiers
import lle_to_rotary
import make_program_eeprom as mpe

NOTE = 60
VELOCITY = 100
NOTE_ON = 1500
NOTE_OFF = 9500
TICKS = 14000
TIMEOUT_S = 900
PIANO_BIND_TICK = 200
#: The oracle boots with the swell pedal at 100 (`lle-amp-stage.md`), the native engine at 127, so
#: organ programs get `CC4 = 127` before the note unless a script moves the pedal itself.
SWELL_TICK = 1200
CHIP_FILES = ("core1_sram.bin", "core2_sram.bin")
#: The SHARC+ FIR accelerator the organ's Leslie runs on (D304, `b3-leslie-fir-accel.md`); a
#: program without rotary renders the same bytes with and without it.
ORACLE_ENV = {"NS4_LLE_FIR_ACCEL": "1"}


def events() -> list[str]:
    """The note of the census in the grammar of `lle_census_native --event`."""
    return [f"{NOTE_ON}:on:{NOTE}:{VELOCITY}", f"{NOTE_OFF}:off:{NOTE}"]


def native_command(
    exe: Path,
    backup: Path,
    work: Path,
    jobs: int,
    only: Path | None,
    script: list[str] | None = None,
) -> list[str]:
    """`script` replaces the census note (`lle_controller_laws.py`)."""
    cmd = [str(exe), str(backup), str(work), "--ticks", str(TICKS), "--jobs", str(jobs)]
    for e in script or events():
        cmd += ["--event", e]
    if only:
        cmd += ["--only-file", str(only)]
    return cmd


def piano_only(row: dict) -> bool:
    return row["engines"] == ["piano"]


def firmware_piano(row: dict) -> bool:
    """Whether the run plays the piano through the SMP post stage and the firmware routing."""
    if "piano" not in row["engines"] or row.get("piano_bus_tap"):
        return False
    return not lle_to_rotary.wanted(row)


def tapped(row: dict) -> bool:
    """Whether the run reads the piano at the SMP bus tap on the assumed routing."""
    return piano_only(row) and not firmware_piano(row)


def mark_piano_bus_tap(work: Path) -> None:
    """Writes `piano_bus_tap` into the index rows with a piano (`--piano-bus-tap`)."""
    rows = load_index(work)
    for row in rows:
        if "piano" in row.get("engines", []):
            row["piano_bus_tap"] = True
    text = "".join(json.dumps(row) + "\n" for row in rows)
    (work / "index.jsonl").write_text(text)


#: Opt-out of the live DSP return (on when unset), read by `lle_engine_run` too.
LIVE_RETURN_ENV = "NS4_LLE_LIVE_RETURN"


def live_return_options() -> list[str]:
    """`--live-return` unless `LIVE_RETURN_ENV` opts out. Without it the ARM's read of the SMP
    voice meters at note-off is answered 0 and the key-up plays at the loudest level."""
    on = lle_switches.switched_on(os.environ.get(LIVE_RETURN_ENV) or "1")
    return ["--live-return"] if on else []


def piano_options(row: dict) -> list[str]:
    piano = row.get("piano")
    if not piano:
        return []
    args = ["--library", piano, "--library-layer", row["piano_layer"]]
    args += ["--library-bind-after", str(PIANO_BIND_TICK), "--npno", piano]
    second = row.get("piano_second")
    if second:
        # both layers on: layer B's piano goes to the ARM as the second entry and to the SMP at
        # its own directory index (`lle-smp-second-piano.md`)
        args += ["--library-second", second, "--library-layer-second", "B"]
        args += ["--npno-second", second]
    return [*args, *live_return_options()]


def native_variant(row: dict, variant: str) -> str:
    """The native WAV the oracle's `variant` compares with: without the piano when mixed and the
    oracle carries none."""
    mixed = "piano" in row["engines"] and not piano_only(row) and not firmware_piano(row)
    return f"{variant}-np" if mixed else variant


def oracle_chips(row: dict) -> dict[str, tuple[int, ...]]:
    """Chip directory to core numbers the run needs."""
    if tapped(row):
        return {"SMP": (1,), "FX": (1, 2), **lle_to_rotary.chips(row)}
    chips: dict[str, tuple[int, ...]] = {"PNO": (1, 2), "ORG": (1, 2), "FX": (1, 2)}
    if "sample" in row["engines"] and row.get("sample"):
        chips["SY"] = (1,)
    if firmware_piano(row):
        chips["SMP"] = (1,)
    return chips


def oracle_events(script: list[str]) -> list[str]:
    """`lle_engine_run` options of a script in the `lle_census_native --event` grammar."""
    flags = {"on": "--note-on", "off": "--note-off", "cc": "--cc", "bend": "--bend"}
    args = []
    for event in script:
        tick, kind, values = event.split(":", 2)
        args += [flags[kind], f"{tick}:{values}"]
    return args


def oracle_config(row: dict, variant: str, script: list[str] | None = None) -> list[str]:
    """`lle_engine_run` options of one program and variant, without `--dir` and `--wav`."""
    dry = variant == "dry"
    reverb = row.get("reverb_type")
    args = ["--runs", "1", "--ticks", str(TICKS), "--keep-boot-ports", "--volume", "127"]
    script = script or events()
    args += oracle_events(script)
    if "organ" in row["engines"] and not any(":cc:4:" in e for e in script):
        args += ["--cc", f"{SWELL_TICK}:4:127"]
    args += ["--fx-reverb", "off" if dry or reverb is None else str(reverb)]
    if tapped(row):
        return [*args, *piano_options(row), "--smp-bus-tap", *lle_to_rotary.options(row)]
    args += ["--fx-routing", "firmware", "--master-clock"]
    if "sample" in row["engines"] and row.get("sample"):
        args += ["--sample", row["sample"]]
        for layer, sample in sorted(row.get("layer_samples", {}).items()):
            args += ["--sample-layer", f"{layer}={sample}"]
    if firmware_piano(row):
        args += piano_options(row)
    return args


def oracle_env(row: dict, base: dict[str, str]) -> dict[str, str]:
    """Environment of one oracle run. The PRU0 delay path needs the firmware routing, which a
    run on the piano bus tap does not use, so it is left out there."""
    env = base | ORACLE_ENV
    if tapped(row):
        env.pop("NS4_LLE_PRU_DELAY", None)
    return env


def link_or_copy(source: Path, link: Path) -> None:
    """A symlink, or a copy where the system refuses one (Windows without the privilege)."""
    try:
        link.symlink_to(source)
    except OSError:
        shutil.copyfile(source, link)


def build_world(world: Path, lle_dir: Path, row: dict, variant: str) -> None:
    """A private image directory: links to the chip images, an EEPROM holding the program."""
    shutil.rmtree(world, ignore_errors=True)
    for chip, cores in oracle_chips(row).items():
        (world / chip).mkdir(parents=True, exist_ok=True)
        for core in cores:
            name = CHIP_FILES[core - 1]
            link_or_copy((lle_dir / chip / name).resolve(), world / chip / name)
        l2 = lle_dir / chip / "core1_l2.bin"
        if l2.exists():
            link_or_copy(l2.resolve(), world / chip / l2.name)
    (world / "arm").mkdir(parents=True, exist_ok=True)
    for bank in (lle_dir / "arm").glob("bank0_*"):
        link_or_copy(bank.resolve(), world / "arm" / bank.name)
    program = Path(row["dry_program" if variant == "dry" else "program"])
    eeprom = (lle_dir / "arm" / "eeprom.bin").read_bytes()
    image = mpe.make_image(eeprom, program.read_bytes(), row["slug"])
    (world / "arm" / "eeprom.bin").write_bytes(image)


def paths(work: Path, slug: str, variant: str) -> tuple[Path, Path]:
    """WAV and status file of one oracle run."""
    base = work / "lle" / f"{slug}.{variant}"
    return base.with_name(base.name + ".wav"), base.with_name(base.name + ".json")


def done(work: Path, slug: str, variant: str) -> bool:
    wav, status = paths(work, slug, variant)
    if not (wav.exists() and status.exists()):
        return False
    record = json.loads(status.read_text())
    return record.get("rc") == 0 and lle_tiers.record_current(record)


def run_oracle(
    work: Path,
    lle_dir: Path,
    exe: Path,
    row: dict,
    variant: str,
    tag: str = "",
    script: list[str] | None = None,
    extra: tuple[str, ...] = (),
) -> dict:
    """One oracle render to `paths(work, slug, variant + tag)`; `extra` options go last."""
    wav, status = paths(work, row["slug"], variant + tag)
    wav.parent.mkdir(parents=True, exist_ok=True)
    world = work / "world" / f"{row['slug']}.{variant}{tag}"
    started = time.monotonic()
    try:
        build_world(world, lle_dir, row, variant)
        cmd = [str(exe), "--dir", str(world), "--wav", str(wav)]
        cmd += [*oracle_config(row, variant, script), *lle_tiers.flags(), *extra]
        env = oracle_env(row, dict(os.environ))
        r = subprocess.run(
            cmd, capture_output=True, text=True, timeout=TIMEOUT_S, check=False, env=env
        )
        rc, tail = r.returncode, (r.stderr or r.stdout)[-600:]
    except (OSError, ValueError, subprocess.TimeoutExpired) as e:
        rc, tail = -1, str(e)[-600:]
    finally:
        shutil.rmtree(world, ignore_errors=True)
    result = {"rc": rc, "seconds": round(time.monotonic() - started, 1)}
    result["sharc_tier"] = lle_tiers.tier()
    if rc != 0:
        result["error"] = tail
    status.write_text(json.dumps(result))
    return result


def load_index(work: Path) -> list[dict]:
    text = (work / "index.jsonl").read_text()
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def jobs_of(rows: list[dict], work: Path) -> list[tuple[dict, str]]:
    """Pending oracle runs. A program without effects gets no second (dry) run: see
    `lle_census_metrics`, which reads its wet run for both."""
    out = []
    for row in rows:
        if "error" in row:
            continue
        variants = ["wet"] if has_no_effects(row) else ["wet", "dry"]
        out += [(row, v) for v in variants if not done(work, row["slug"], v)]
    return out


def has_no_effects(row: dict) -> bool:
    return row.get("fx") == "" and row.get("master_compressor") == 0


#: Environment switches that change what the same harness binary renders, with the value the
#: harness takes when unset (`""`: off, left out of the stamp).
ORACLE_SWITCHES = {
    "NS4_LLE_FX_FW_RATE": "1",
    "NS4_LLE_FX_FIR": "1",
    "NS4_LLE_PRU_DELAY": "1",
    "NS4_LLE_IIR_ACCEL": "1",
    "NS4_LLE_OUTPUT_AA": "",
    LIVE_RETURN_ENV: "1",
}


def oracle_stamp(lle_dir: Path, exe: Path) -> str:
    """Identity of the oracle: the binary, the images it boots, the switches and the SHARC tier."""
    files = [exe, *sorted(lle_dir.glob("*/*.bin"))]
    lines = [f"{p.name} {hashlib.sha256(p.read_bytes()).hexdigest()}" for p in files]
    values = {n: os.environ.get(n) or default for n, default in ORACLE_SWITCHES.items()}
    if not lle_switches.switched_on(values["NS4_LLE_FX_FW_RATE"]):
        # the PRU0 path runs once per tone pass, so the harness leaves it off at the half rate
        values["NS4_LLE_PRU_DELAY"] = "0"
    lines += [f"{n}={v}" for n, v in values.items() if v]
    if lle_to_rotary.enabled():
        lines.append(f"{lle_to_rotary.ENV}=1")
    return "\n".join([*lines, " ".join(lle_tiers.flags())])


def claim_work(work: Path, stamp: str) -> None:
    """Ties a work directory to one oracle: its finished renders are reused on a resume."""
    mark = work / "oracle.stamp"
    if not mark.exists():
        if any((work / "lle").glob("*.json")):
            raise SystemExit(f"{work} holds oracle renders of an unknown oracle: use a new one")
        mark.write_text(stamp)
    elif mark.read_text() != stamp:
        raise SystemExit(f"{work} was rendered by another oracle: use a new work directory")


def cmd_run(ns: argparse.Namespace) -> int:
    work = ns.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    if not (work / "index.jsonl").exists():
        cmd = native_command(ns.bin / "lle_census_native", ns.backup, work, ns.jobs, ns.only_file)
        subprocess.run(cmd, check=True)
    exe = (ns.bin / "lle_engine_run").resolve()
    stamp = oracle_stamp(ns.lle_dir, exe)
    if ns.piano_bus_tap:
        stamp += "\npiano-bus-tap"
    claim_work(work, stamp)
    if ns.piano_bus_tap:
        mark_piano_bus_tap(work)
    pending = jobs_of(load_index(work), work)
    print(f"{len(pending)} oracle runs pending", flush=True)
    failed = 0
    with ThreadPoolExecutor(ns.jobs) as pool:
        runs = pool.map(lambda j: (j, run_oracle(work, ns.lle_dir, exe, *j)), pending)
        for n, ((row, variant), result) in enumerate(runs, 1):
            failed += result["rc"] != 0
            print(f"{n}/{len(pending)} {row['slug']} {variant} {result}", flush=True)
    print(f"done, {failed} failed")
    return 1 if failed else 0


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    run = sub.add_parser("run", help="render both sides of every factory program")
    run.add_argument("--work", type=Path, required=True)
    run.add_argument("--lle-dir", type=Path, required=True)
    run.add_argument("--backup", type=Path, required=True)
    run.add_argument("--bin", type=Path, default=Path("target/release"))
    run.add_argument("--jobs", type=int, default=4)
    run.add_argument("--only-file", type=Path, help="backup entry names, one per line")
    run.add_argument(
        "--piano-bus-tap",
        action="store_true",
        help="read pianos at the SMP layer bus, before the post stage (the old stand-in)",
    )
    run.set_defaults(func=cmd_run)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    sys.exit(main())
