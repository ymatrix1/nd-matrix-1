#!/usr/bin/env python3
"""The velocity low-pass of `SAMPLES` voices, asked of the firmware.

* `verify` runs the PNO core 2 audio loop (`0x124EA8`) in `sharc-run` for every filter flag word
  and compares it with `step` below.
* `census` loads every `.nsmp4` of a backup into a carrier program in `lle_engine_run`
  (`--sample-sty`), plays one note and compares the DSP's flag word and coefficients with
  `flags` and `coefficient`.

Note: `docs/research/sample-vel-filter.md`.

    cargo build --release -p nord-sharc --bin sharc-run -p nord-tools --bin lle_engine_run
    uv run python tools/sample_vel_lle.py verify target/fw_unpacked/bank0_CODE.bin
    uv run python tools/sample_vel_lle.py census BACKUP.ns4b LLE_DIR

Reads local firmware and vendor samples; prints numbers only (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import random
import re
import struct
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import sample_eq_lle as eq  # noqa: E402
import sample_pitch_census as spc  # noqa: E402
import sample_style_decode as ssd  # noqa: E402
import sty_env_table as et  # noqa: E402
from sample_eq_lle import bits, f32  # noqa: E402

#: VERIFIED (`census`): DSP flag word per `sty` byte 4. Bit 0 state variable low-pass, bits 1
#: and 2 one pole sections, bit 3 the peaking EQ band.
FLAGS = {0: 7, 1: 1, 2: 2, 3: 8, 4: 14, 5: 10, 6: 0}
#: VERIFIED (`census`): DM word of position 0 of the coefficient table (PNO core 2).
TABLE_CENTRE = 0xB10D6
#: VERIFIED (`census`): the table index is this far above the sounding key.
INDEX_OFFSET = 4
#: Voice record words of the first voice: gain, one pole 1, one pole 2, `f`, `-q`, low gain.
RECORD, FLAG_WORD = 0xE06E8, 0xE0028
#: ASSUMED cause (the interpreter keeps 40 bit registers, as in `sample_eq_lle`), measured
#: bound over 600 cases (max 5.5e-6 relative): two sections round one step more.
TOLERANCE = 1e-5
#: The carrier program of `census`: one `SAMPLES` layer, filter off.
CARRIER = "Program/Bank C/Pop Brass 3.ns4p"


def position(points: tuple[int, int, int], key: int, velocity_word: int) -> int:
    """Table position of `key` for `sty` bytes 85..87 and the velocity weight (Q1.31)."""
    low = tuple(p - 64 for p in points)
    curve = et.anchored(low, min(max(key + INDEX_OFFSET, 0), 128), extrapolate=True)
    top = (low[1] + min(max(curve - low[1], -128), 127)) & 0xFF
    floor = top - 256 if top > 127 else top
    return min(max(floor + (((64 - floor) * velocity_word) >> 31), -64), 64)


def step(
    x: float, c: tuple[float, float], svf: tuple[float, float, float, float, float], state: list
) -> float:
    """One frame: two one pole sections (`c`), then the state variable block `(f, -q, low, dry,
    band)` gains. `state` is `[z1, z2, band, low]`, updated in place; single precision."""
    z1, z2, band, low = state
    z1 = f32(f32(c[0] * x) + f32(z1 * f32(1 - c[0])))
    z2 = f32(f32(c[1] * z1) + f32(z2 * f32(1 - c[1])))
    f, neg_q, low_gain, dry, band_gain = svf
    low = f32(low + f32(f * band))
    high = f32(z2 + f32(f32(neg_q * band) - low))
    band = f32(band + f32(f * high))
    state[:] = [z1, z2, band, low]
    return f32(f32(f32(low_gain * low) + f32(dry * z2)) + f32(band_gain * band))


def setup(flag: int, c: float, rng: random.Random) -> tuple[tuple, tuple]:
    """The words the note-on leaves in the voice for `flag` and coefficient `c`."""
    poles = (c if flag & 2 else 1.0, c if flag & 4 else 1.0)
    svf = (f32(0.1), f32(-1.9), 0.0, 1.0, 0.0)
    if flag & 1:
        svf = (c, f32(c - 2.0), 1.0, 0.0, 0.0)
    if flag & 8:
        f, q, k = rng.uniform(0.05, 1.2), rng.uniform(0.2, 2), rng.uniform(-1, 3)
        svf = (f32(f), f32(-q), 0.0, 1.0, f32(k))
    return poles, svf


def check_case(binary: Path, image: Path, flag: int, rng: random.Random) -> list[float]:
    """Errors of one random pass of the firmware's audio loop against `step`."""  # pragma: no cover
    c = f32(rng.choice([rng.uniform(0.002, 1.0), rng.uniform(0.002, 0.05)]))
    poles, svf = setup(flag, c, rng)
    x = [f32(rng.uniform(-0.5, 0.5)) for _ in range(2)]
    state = [f32(rng.uniform(-0.1, 0.1)) for _ in range(4)]
    v = eq.VOICE
    words = [(32, 1.0), (31, poles[0]), (30, poles[1]), (22, 1.0), (29, svf[0]), (28, svf[1])]
    words += [(27, svf[2]), (26, svf[3]), (25, svf[4])]
    words += [(20, state[0]), (18, state[1]), (16, state[2]), (14, state[3])]
    pokes = {v - at: bits(word) for at, word in words}
    pokes |= {eq.POINTERS - 18: v, eq.BUFFERS - 13: bits(x[0]), eq.BUFFERS - 11: bits(x[1])}
    regs = {"I3": eq.POINTERS, "I2": eq.BUFFERS}
    dumps = eq.run_dsp(binary, image, eq.AUDIO_ENTRY, eq.AUDIO_STEPS, regs, pokes)
    voice, out = dumps[v - 32], dumps[eq.BUFFERS - 16]
    want = [step(sample, poles, svf, state) for sample in x]
    pairs = [(out[3], want[0]), (out[5], want[1])]
    pairs += [(voice[32 - at], state[i]) for i, at in enumerate((20, 18, 16, 14))]
    return [eq.error(word, value) for word, value in pairs]


def cmd_verify(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the firmware image
    rng = random.Random(ns.seed)
    flags = [f for f in FLAGS.values() if f]
    with tempfile.TemporaryDirectory() as tmp:
        image = Path(tmp) / "pno2.bin"
        image.write_bytes(eq.pno_core2_image(ns.image.read_bytes()))
        errors = [
            e
            for i in range(ns.cases)
            for e in check_case(ns.sharc_run, image, flags[i % len(flags)], rng)
        ]
    over = sum(not e <= TOLERANCE for e in errors)
    print(
        f"{ns.cases} cases, {len(errors)} words, {over} over {TOLERANCE:g}, max {max(errors):.2e}"
    )
    return int(bool(over))


def sty_of(sample: bytes) -> bytes:
    """The `\\0sty` payload of an `.nsmp4`, empty without one."""
    return next((p for tag, p in ssd.parse_chunks(sample) if tag == b"\x00sty"), b"")


def predicted(sty: bytes, key: int, weight: int, table: list[int]) -> tuple[int, list]:
    """`(flag word, [pole 1, pole 2, f])`, `None` where the mode does not write the word."""
    flag = FLAGS[sty[4]]
    word = table[position(tuple(sty[85:88]), key, weight) + 64]
    return flag, [
        word if flag & 2 else None,
        word if flag & 4 else None,
        word if flag & 1 else None,
    ]


def census_one(ns: argparse.Namespace, name: str, program: bytes) -> tuple[str, str]:
    """`(sample, verdict)` of one sample in the carrier program."""  # pragma: no cover
    with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(ns.backup) as z:
        work = Path(tmp)
        (work / "p.ns4p").write_bytes(program)
        image = spc.image_dir(ns.lle_dir.resolve(), work / "img", work / "p.ns4p")
        sample = z.read(name)
        (work / "s.nsmp4").write_bytes(sample)
        cmd = [str(ns.binary), "--dir", str(image), "--ticks", "2300", "--runs", "1"]
        cmd += ["--keep-boot-ports", "--volume", "127", "--master-clock", "--sharc-tier", "uop"]
        cmd += ["--sample", str(work / "s.nsmp4"), "--sample-sty"]
        cmd += ["--note-on", f"2000:{ns.key}:{ns.velocity}"]
        cmd += ["--probe", f"pno2:{RECORD:#x}:4", "--probe", f"pno2:{FLAG_WORD:#x}:1"]
        done = subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=False)
    found = re.findall(r"probe pno2:0x[0-9a-f]+\+\d+: .*last \[([^\]]*)\]", done.stdout)
    if len(found) != 2:
        return name, f"no probe: {done.stderr.strip()[-200:]}"
    record = [int(w, 16) for w in found[0].split()]
    pno = (ns.lle_dir / "PNO" / "core2_sram.bin").read_bytes()
    table = [struct.unpack_from("<I", pno, 4 * (TABLE_CENTRE + p))[0] for p in range(-64, 65)]
    weight = ns.weight if ns.weight is not None else ns.key_byte << 24
    flag, words = predicted(sty_of(sample), ns.key, weight, table)
    if int(found[1], 16) != flag:
        return name, f"flag {int(found[1], 16):#x}, predicted {flag:#x}"
    wrong = [i for i, w in enumerate(words) if w is not None and record[i + 1] != w]
    return name, f"words {wrong} differ" if wrong else ("ok filtered" if flag & 7 else "ok")


def cmd_census(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the local firmware
    with zipfile.ZipFile(ns.backup) as z:
        program = z.read(CARRIER)
        names = [n for n in z.namelist() if n.endswith(".nsmp4")]
    with cf.ThreadPoolExecutor(ns.jobs) as pool:
        results = list(pool.map(lambda n: census_one(ns, n, program), names))
    bad = [(n, v) for n, v in results if not v.startswith("ok")]
    for name, verdict in bad:
        print(f"{name}: {verdict}")
    filtered = sum(v == "ok filtered" for _, v in results)
    print(f"{len(results)} samples, {filtered} with a low-pass equal, {len(bad)} differ")
    return int(bool(bad) or not results)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    v = sub.add_parser("verify")
    v.add_argument("image", type=Path, help="bank0_CODE.bin")
    v.add_argument("--sharc-run", type=Path, default=Path("target/release/sharc-run"))
    v.add_argument("--seed", type=int, default=1)
    v.add_argument("--cases", type=int, default=600)
    v.set_defaults(func=cmd_verify)
    c = sub.add_parser("census")
    c.add_argument("backup", type=Path)
    c.add_argument("lle_dir", type=Path)
    c.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    c.add_argument("--key", type=int, default=60)
    c.add_argument("--velocity", type=int, default=40)
    c.add_argument("--key-byte", type=int, default=12, help="ARM key byte of --velocity")
    c.add_argument("--weight", type=lambda s: int(s, 0), help="Q1.31, overrides --key-byte")
    c.add_argument("--jobs", type=int, default=4)
    c.set_defaults(func=cmd_census)
    ns = ap.parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    sys.exit(main())
