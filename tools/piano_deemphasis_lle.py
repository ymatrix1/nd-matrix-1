#!/usr/bin/env python3
"""Compare native piano de-emphasis (off vs on) against the LLE firmware path.

Proves whether the LLE's SMP firmware itself writes section 0 of the IIR accelerator
coefficient buffer (`DM(0xB2073)` left, `DM(0xB20C7)` right) from header byte `0xB5` of
the `.npno`, with no injected DSP messages or poked coefficients, and compares native
renders with and without de-emphasis against the LLE across several sounds and velocities.

    uv run python tools/piano_deemphasis_lle.py probe \\
        --backup "<backup>.ns4b" --lle-dir DIR --bin-dir target/release --work W
    uv run python tools/piano_deemphasis_lle.py compare \\
        --backup "<backup>.ns4b" --lle-dir DIR --bin-dir target/release --work W \\
        --out result.csv [--off-flag ""] [--on-flag --firmware-piano-deemphasis]

Keep `--work` outside the repository (it holds extracted programs, sounds, and WAVs).
Only derived numbers are written to `--out`.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import shutil
import subprocess
import sys
import wave
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import make_program_eeprom as mpe
import numpy as np
from arm_piano_deemphasis import expected_words
from smp_tap_report import read_wav_f32

SECTION0_LEFT = 0xB2073
SECTION0_RIGHT = 0xB20C7
SECTION1_LEFT = 0xB207A

DEFAULT_CASES: tuple[tuple[str, str, str, int], ...] = (
    (
        "Astoria_Grand",
        "Program/Bank A/Astoria Grand.ns4p",
        "Piano/Grand/Astoria Grand Lrg 6.1.npno",
        1,
    ),
    (
        "Velvet_Grand",
        "Program/Bank A/Velvet Grand.ns4p",
        "Piano/Grand/Velvet Grand Med 6.1.npno",
        1,
    ),
    (
        "Felt_Upright",
        "Program/Bank A/Felt Upright.ns4p",
        "Piano/Upright/Felt Upright Lrg 6.2.npno",
        1,
    ),
    (
        "Classic_Wurly",
        "Program/Bank A/Classic Wurly.ns4p",
        "Piano/Electric/Wurlitzer 1  6.3.npno",
        2,
    ),
    (
        "French_Harpsi",
        "Program/Bank B/French Harpsi.ns4p",
        "Piano/Clavinet/French Harpsi 1D  6.1.npno",
        0,
    ),
    (
        "Classic_Wah_Clav",
        "Program/Bank A/Classic Wah Clav.ns4p",
        "Piano/Clavinet/Clavinet D6  6.1.npno",
        0,
    ),
)

DEFAULT_VELOCITIES: tuple[int, ...] = (40, 80, 110)
BANDS: tuple[tuple[str, float, float], ...] = (
    ("low", 60.0, 500.0),
    ("mid", 500.0, 2000.0),
    ("high", 2000.0, 6000.0),
    ("air", 6000.0, 12000.0),
)
PROBE_RE = re.compile(r"probe\s+smp:(0x[0-9a-fA-F]+)\+\d+:.*?last\s+\[([0-9a-fA-F ]+)\]")
WWATCH_RE = re.compile(r"pc\s+(0x[0-9a-fA-F]+):\s+(\d+)\s+stores\s+of")
TICK_RATE_HZ = 24000.0


def parse_probe_output(text: str) -> tuple[dict[int, list[int]], list[tuple[str, int]]]:
    """Extracts last words per probed address and `(pc, store_count)` pairs from stdout."""
    probes: dict[int, list[int]] = {}
    for match in PROBE_RE.finditer(text):
        addr = int(match.group(1), 16)
        words = [int(tok, 16) for tok in match.group(2).split()]
        probes[addr] = words
    stores = [(m.group(1), int(m.group(2))) for m in WWATCH_RE.finditer(text)]
    return probes, stores


def probe_matches_row(probes: dict[int, list[int]], row: int) -> bool:
    """True when both left and right section 0 buffers hold the firmware row for `row`."""
    want = expected_words(row)
    if want is None:
        return False
    return probes.get(SECTION0_LEFT) == want and probes.get(SECTION0_RIGHT) == want


def read_mono_wav(path: Path) -> tuple[int, np.ndarray]:
    """Reads a PCM or IEEE float WAV and averages channels to mono float64."""
    try:
        sr, data = read_wav_f32(path.read_bytes())
        return int(sr), data.astype(np.float64).mean(axis=1)
    except ValueError:
        with wave.open(str(path), "rb") as w:
            sr, ch, sw = w.getframerate(), w.getnchannels(), w.getsampwidth()
            raw = w.readframes(w.getnframes())
        if sw == 2:
            data = np.frombuffer(raw, dtype="<i2").astype(np.float64) / 32768.0
            return sr, data.reshape(-1, ch).mean(axis=1)
        raise ValueError(f"unsupported sample width {sw} in {path}")


def band_metrics(
    lle_mono: np.ndarray,
    lle_sr: int,
    nat_mono: np.ndarray,
    nat_sr: int,
    on_tick: int,
    off_tick: int,
) -> dict[str, float]:
    """Computes level-aligned held-note band deltas, colour gap, band RMSE, and centroids."""

    def held_slice(x: np.ndarray, sr: int) -> np.ndarray:
        a = int((on_tick / TICK_RATE_HZ + 0.05) * sr)
        b = int((off_tick / TICK_RATE_HZ - 0.05) * sr)
        return x[a : min(b, len(x))]

    def spectrum(x: np.ndarray, sr: int) -> tuple[np.ndarray, np.ndarray]:
        win = np.hanning(len(x))
        return np.fft.rfftfreq(len(x), 1.0 / sr), np.abs(np.fft.rfft(x * win))

    def band_db(f: np.ndarray, mag: np.ndarray, lo: float, hi: float) -> float:
        mask = (f >= lo) & (f < hi)
        return float(20.0 * np.log10(np.sqrt(np.mean(mag[mask] ** 2)) + 1e-20))

    def centroid(f: np.ndarray, mag: np.ndarray) -> float:
        mask = (f >= 50.0) & (f <= 12000.0)
        power = mag[mask] ** 2
        return float(np.sum(f[mask] * power) / (np.sum(power) + 1e-20))

    lh, nh = held_slice(lle_mono, lle_sr), held_slice(nat_mono, nat_sr)
    rms_l = float(np.sqrt(np.mean(lh**2) + 1e-20))
    rms_n = float(np.sqrt(np.mean(nh**2) + 1e-20))
    lvl_db = float(20.0 * np.log10(rms_n / rms_l))

    fl, sl = spectrum(lh, lle_sr)
    fn, sn = spectrum(nh, nat_sr)
    diffs: dict[str, float] = {}
    for name, lo, hi in BANDS:
        diffs[name] = (band_db(fn, sn, lo, hi) - band_db(fl, sl, lo, hi)) - lvl_db
    vals = list(diffs.values())
    return {
        "level_db": lvl_db,
        "colour_db": max(vals) - min(vals),
        "rmse_db": float(np.sqrt(np.mean(np.square(vals)))),
        "low_db": diffs["low"],
        "mid_db": diffs["mid"],
        "high_db": diffs["high"],
        "air_db": diffs["air"],
        "lle_centroid_hz": centroid(fl, sl),
        "nat_centroid_hz": centroid(fn, sn),
    }


def _exe(bin_dir: Path, stem: str) -> Path:
    cand = bin_dir / f"{stem}.exe"
    return cand if cand.exists() else bin_dir / stem


def file_sha256(path: Path) -> str:
    """Returns the hex SHA-256 digest of `path`."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def render_cache_key(binary_sha256: str, **params: object) -> str:
    """Builds a deterministic cache key from a binary digest and render parameters."""
    payload = json.dumps({"binary_sha256": binary_sha256, **params}, sort_keys=True)
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()


def read_cache_key(meta_path: Path) -> str | None:
    """Reads the stored cache key from `meta_path`, or None if missing/invalid."""
    try:
        data = json.loads(meta_path.read_text(encoding="utf-8"))
        key = data.get("key")
        return key if isinstance(key, str) else None
    except (OSError, json.JSONDecodeError, AttributeError):
        return None


def write_cache_key(meta_path: Path, key: str) -> None:
    """Writes `key` into the JSON sidecar file at `meta_path`."""
    meta_path.parent.mkdir(parents=True, exist_ok=True)
    meta_path.write_text(json.dumps({"key": key}, sort_keys=True) + "\n", encoding="utf-8")


def _prepare_world(
    work: Path, lle_dir: Path, backup: zipfile.ZipFile, slug: str, prog: str, npno: str
) -> tuple[Path, bytes]:
    world = work / f"world_{slug}"
    npno_bytes = backup.read(npno)
    if not world.exists():
        for chip in ("PNO", "ORG", "FX", "SMP"):
            (world / chip).mkdir(parents=True, exist_ok=True)
            for src in (lle_dir / chip).glob("*"):
                shutil.copyfile(src, world / chip / src.name)
        (world / "arm").mkdir(parents=True, exist_ok=True)
        for src in (lle_dir / "arm").glob("bank0_*"):
            shutil.copyfile(src, world / "arm" / src.name)
        eeprom = (lle_dir / "arm" / "eeprom.bin").read_bytes()
        (world / "arm" / "eeprom.bin").write_bytes(mpe.make_image(eeprom, backup.read(prog), slug))
        (world / "sound.npno").write_bytes(npno_bytes)
    return world, npno_bytes


def _lle_base_cmd(
    exe: Path, world: Path, ticks: int, on_tick: int, off_tick: int, vel: int
) -> list[str]:
    return [
        str(exe),
        "--dir",
        str(world),
        "--runs",
        "1",
        "--ticks",
        str(ticks),
        "--keep-boot-ports",
        "--volume",
        "127",
        "--fx-reverb",
        "off",
        "--fx-routing",
        "firmware",
        "--master-clock",
        "--library",
        str(world / "sound.npno"),
        "--library-layer",
        "A",
        "--library-bind-after",
        "200",
        "--npno",
        str(world / "sound.npno"),
        "--live-return",
        "--note-on",
        f"{on_tick}:60:{vel}",
        "--note-off",
        f"{off_tick}:60",
    ]


def cmd_probe(ns: argparse.Namespace) -> int:
    ns.work.mkdir(parents=True, exist_ok=True)
    exe = _exe(ns.bin_dir, "lle_engine_run")
    bad = 0
    with zipfile.ZipFile(ns.backup) as bk:
        for slug, prog, npno, expected_row in DEFAULT_CASES:
            world, npno_bytes = _prepare_world(ns.work, ns.lle_dir, bk, slug, prog, npno)
            row = npno_bytes[0xB5]
            cmd = [
                *_lle_base_cmd(exe, world, 3000, 1500, 2500, 100),
                "--probe",
                f"smp:{SECTION0_LEFT:#x}:5",
                "--probe",
                f"smp:{SECTION0_RIGHT:#x}:5",
                "--probe",
                f"smp:{SECTION1_LEFT:#x}:5",
                "--wwatch",
                f"smp:{SECTION0_LEFT:#x}:5",
            ]
            res = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
            probes, stores = parse_probe_output(res.stdout)
            ok = (
                res.returncode == 0
                and row == expected_row
                and probe_matches_row(probes, row)
                and bool(stores)
            )
            bad += not ok
            left_hex = " ".join(f"{w:08x}" for w in probes.get(SECTION0_LEFT, []))
            print(
                f"{slug:18s} byte={row} stores={stores} left=[{left_hex}] {'OK' if ok else 'FAIL'}",
                flush=True,
            )
    print(f"{len(DEFAULT_CASES)} cases, {bad} failed")
    return 1 if bad else 0


def cmd_compare(ns: argparse.Namespace) -> int:
    ns.work.mkdir(parents=True, exist_ok=True)
    lle_exe = _exe(ns.bin_dir, "lle_engine_run")
    nat_exe = _exe(ns.bin_dir, "lle_census_native")
    cases = [c for c in DEFAULT_CASES if c[0] != "Classic_Wah_Clav"]
    vels = [int(v) for v in ns.velocities.split(",") if v.strip()]
    ticks, on_tick, off_tick = 10000, 1500, 7000
    with zipfile.ZipFile(ns.backup) as bk:
        worlds = {
            slug: _prepare_world(ns.work, ns.lle_dir, bk, slug, prog, npno)[0]
            for slug, prog, npno, _ in cases
        }

    lle_sha = file_sha256(lle_exe)
    nat_sha = file_sha256(nat_exe)

    def run_lle(job: tuple[str, int]) -> tuple[str, int, int]:
        slug, vel = job
        out_wav = ns.work / f"lle_{slug}_v{vel}.wav"
        meta = ns.work / f"lle_{slug}_v{vel}.meta.json"
        key = render_cache_key(
            lle_sha, slug=slug, ticks=ticks, on_tick=on_tick, off_tick=off_tick, vel=vel
        )
        if out_wav.exists() and read_cache_key(meta) == key:
            return slug, vel, 0
        out_wav.unlink(missing_ok=True)
        meta.unlink(missing_ok=True)
        cmd = [
            *_lle_base_cmd(lle_exe, worlds[slug], ticks, on_tick, off_tick, vel),
            "--wav",
            str(out_wav),
        ]
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        if res.returncode == 0:
            write_cache_key(meta, key)
        return slug, vel, res.returncode

    jobs = [(slug, vel) for slug, _, _, _ in cases for vel in vels]
    with ThreadPoolExecutor(max_workers=ns.jobs) as ex:
        for slug, vel, rc in ex.map(run_lle, jobs):
            if rc != 0:
                print(f"LLE FAILED: {slug} v{vel} rc={rc}", file=sys.stderr)
                return 1
            print(f"LLE {slug} v{vel}: ok", flush=True)

    only_text = "\n".join(prog for _, prog, _, _ in cases) + "\n"
    only_f = ns.work / "only.txt"
    only_f.write_text(only_text, encoding="utf-8")
    off_flags = ns.off_flag.split() if ns.off_flag else []
    on_flags = ns.on_flag.split() if ns.on_flag else []
    for vel in vels:
        for mode, extra in (("off", off_flags), ("on", on_flags)):
            nw = ns.work / f"nat_{mode}_v{vel}"
            meta = ns.work / f"nat_{mode}_v{vel}.meta.json"
            key = render_cache_key(
                nat_sha,
                mode=mode,
                flags=extra,
                ticks=ticks,
                on_tick=on_tick,
                off_tick=off_tick,
                vel=vel,
                only=only_text,
            )
            if not (list(nw.rglob("*dry.wav")) and read_cache_key(meta) == key):
                if nw.exists():
                    shutil.rmtree(nw)
                meta.unlink(missing_ok=True)
                cmd = [
                    str(nat_exe),
                    str(ns.backup),
                    str(nw),
                    "--ticks",
                    str(ticks),
                    "--jobs",
                    str(ns.jobs),
                    "--event",
                    f"{on_tick}:on:60:{vel}",
                    "--event",
                    f"{off_tick}:off:60",
                    "--only-file",
                    str(only_f),
                    *extra,
                ]
                res = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
                if res.returncode != 0:
                    print(f"NAT {mode} v{vel} FAILED: {res.stderr[-300:]}", file=sys.stderr)
                    return 1
                write_cache_key(meta, key)
            print(f"NAT {mode} v{vel}: ok", flush=True)

    rows_out: list[dict[str, object]] = []
    print(
        f"{'Program':15s} {'Row':>3s} {'Vel':>3s} | "
        f"{'off_clr':>7s} {'on_clr':>7s} {'d_clr':>6s} | "
        f"{'off_rms':>7s} {'on_rms':>7s} | "
        f"{'off_hi':>6s} {'on_hi':>6s} | {'off_air':>7s} {'on_air':>7s} | "
        f"{'LLE_c':>6s} {'off_c':>6s} {'on_c':>6s}"
    )
    for slug, prog, _, row in cases:
        bank, name = prog.split("/")[1], prog.split("/")[2][:-5]
        nat_stem = f"{bank}__{name}".replace(" ", "_")
        for vel in vels:
            lle_wav = ns.work / f"lle_{slug}_v{vel}.wav"
            off_wav = next((ns.work / f"nat_off_v{vel}").rglob(f"*{nat_stem}*dry.wav"))
            on_wav = next((ns.work / f"nat_on_v{vel}").rglob(f"*{nat_stem}*dry.wav"))
            lsr, lmono = read_mono_wav(lle_wav)
            _, omono = read_mono_wav(off_wav)
            _, nmono = read_mono_wav(on_wav)
            om = band_metrics(lmono, lsr, omono, 48000, on_tick, off_tick)
            nm = band_metrics(lmono, lsr, nmono, 48000, on_tick, off_tick)
            print(
                f"{slug:15s} {row:3d} {vel:3d} | "
                f"{om['colour_db']:7.2f} {nm['colour_db']:7.2f} "
                f"{nm['colour_db'] - om['colour_db']:+6.2f} | "
                f"{om['rmse_db']:7.2f} {nm['rmse_db']:7.2f} | "
                f"{om['high_db']:+6.2f} {nm['high_db']:+6.2f} | "
                f"{om['air_db']:+7.2f} {nm['air_db']:+7.2f} | "
                f"{om['lle_centroid_hz']:6.0f} {om['nat_centroid_hz']:6.0f} "
                f"{nm['nat_centroid_hz']:6.0f}"
            )
            rows_out.append(
                {
                    "program": slug,
                    "row": row,
                    "velocity": vel,
                    "off_colour_db": round(om["colour_db"], 3),
                    "on_colour_db": round(nm["colour_db"], 3),
                    "delta_colour_db": round(nm["colour_db"] - om["colour_db"], 3),
                    "off_rmse_db": round(om["rmse_db"], 3),
                    "on_rmse_db": round(nm["rmse_db"], 3),
                    "off_low_db": round(om["low_db"], 3),
                    "on_low_db": round(nm["low_db"], 3),
                    "off_mid_db": round(om["mid_db"], 3),
                    "on_mid_db": round(nm["mid_db"], 3),
                    "off_high_db": round(om["high_db"], 3),
                    "on_high_db": round(nm["high_db"], 3),
                    "off_air_db": round(om["air_db"], 3),
                    "on_air_db": round(nm["air_db"], 3),
                    "lle_centroid_hz": round(om["lle_centroid_hz"], 1),
                    "off_centroid_hz": round(om["nat_centroid_hz"], 1),
                    "on_centroid_hz": round(nm["nat_centroid_hz"], 1),
                }
            )
    if ns.out:
        ns.out.parent.mkdir(parents=True, exist_ok=True)
        with ns.out.open("w", newline="", encoding="utf-8") as f:
            writer = csv.DictWriter(f, fieldnames=list(rows_out[0].keys()))
            writer.writeheader()
            writer.writerows(rows_out)
    return 0


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("probe", "compare"):
        sp = sub.add_parser(name)
        sp.add_argument("--backup", type=Path, required=True)
        sp.add_argument("--lle-dir", type=Path, required=True)
        sp.add_argument("--bin-dir", type=Path, required=True)
        sp.add_argument("--work", type=Path, required=True)
        if name == "compare":
            sp.add_argument("--velocities", default=",".join(map(str, DEFAULT_VELOCITIES)))
            sp.add_argument("--jobs", type=int, default=4)
            sp.add_argument("--off-flag", default="")
            sp.add_argument("--on-flag", default="--firmware-piano-deemphasis")
            sp.add_argument("--out", type=Path)
    return ap


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - invokes local binaries
    ns = build_parser().parse_args(argv)
    return cmd_probe(ns) if ns.cmd == "probe" else cmd_compare(ns)


if __name__ == "__main__":
    sys.exit(main())
