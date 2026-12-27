#!/usr/bin/env python3
"""The String samples' special release of OS v1.30: firmware checks of the engine's laws.

`docs/research/sample-string-release.md`. The engine side is `synth/string_release.rs`. Sample
chunks and programs are vendor files: give local paths, nothing is written to the repository (D20).

    # loader bytes and the 129 words of the second per-key table (ARM emulator)
    uv run --with unicorn --with capstone python tools/sty_string_release.py arm \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/string-release.snap --ns4b FACTORY.ns4b \\
        --member "Samp Lib/Strings Ensemble/Spitfire String Quintet 4.2.nsmp4"

    # the release on PNO core 2 of the full machine (`lle_engine_run`), and the level table
    uv run --with unicorn --with capstone python tools/sty_string_release.py lle \\
        LLE_DIR "Fast Quintet.ns4p" QUINTET.nsmp4

`LLE_DIR` is the image directory of `sample_pitch_census.py`.
"""

from __future__ import annotations

import argparse
import math
import re
import struct
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import sty_env_table as env

# Bytes of the `\0sty` chunk (`cbin/sample_string_release.rs`).
PRESENT, ENABLE, CURVES = 94, 95, 96
# Parsed-struct offsets of the three curves and the reader of the table.
CURVE_AT = (0x158, 0x164, 0x170)
SENDER, TABLE_DM, WORDS = 0xC01BBE4C, 0xB19C8, 129
# Voice record of PNO core 2 for the first voice: A, target, gain, coefficient.
VOICE_DM = 0xE06F0
LEVEL_DM, KEY_OFFSET = 0xB10D6, 4
# Absolute bit of the Amp release knob of layer A in the program "Fast Quintet".
RELEASE_BIT = 4681
RATES = Path(__file__).resolve().parents[1] / "docs/research/data/synth-env-rates-settled.csv"
# The engine's level law (`synth/string_release.rs`).
LEVEL_KNEE, LEVEL_SPAN = 116, 46.0
LEVEL_POLY = (-54.017392, 63.520257, 7.158296, -33.167629, 60.871647, -46.524437)

Curves = tuple[tuple[int, int, int], tuple[int, int, int], tuple[int, int, int]]


def curves(payload: bytes) -> Curves | None:
    """`(level, rate, release)` curves of a `sty` payload, `None` when the block is off."""
    if len(payload) < CURVES + 9 or not payload[PRESENT] or payload[ENABLE] != 1:
        return None
    a, b, c = (tuple(payload[CURVES + 3 * k + j] for k in range(3)) for j in range(3))
    return a, b, c


def table_word(index: int, c: Curves) -> int:
    """Word `index` of the second per-key table: level curve on top, rate curve in byte 1."""
    a, b = (env.anchored(v, index, extrapolate=False) - 64 for v in c[:2])
    return ((a & 0xFF) << 24) | ((b & 0xFF) << 8)


def level(position: int) -> float:
    """Gain of level position `-64..=64`."""
    n = min(max(position, -64), 64) + 64
    if n >= LEVEL_KNEE:
        return 1.0 - (128 - n) / LEVEL_SPAN
    return 10.0 ** (sum(k * (n / 128) ** i for i, k in enumerate(LEVEL_POLY)) / 20.0)


def key_terms(key: int, c: Curves) -> tuple[int, int, int]:
    """`(A - 64, B - 64, C - max(C))` of a MIDI key."""
    index = key + KEY_OFFSET
    a, b, r = (env.anchored(v, index, extrapolate=False) for v in c)
    return a - 64, b - 64, r - max(c[2])


def position(a: int, offset: int, knob: int) -> int:
    """Level position of the target for Amp release `knob` (`a`, `offset` from `key_terms`)."""
    x = (knob - 64 + offset) / 128
    w = min(max((x - 0.03) * 10, -0.5), 0.5) + 0.5
    return round(a + (64 - a) * w)


def rate_bits(path: Path = RATES) -> dict[int, int]:
    """Settled decay / release coefficient words by signed index."""
    rows = [line.split(",") for line in path.read_text().splitlines()[1:]]
    return {int(r[0]): int(r[5], 16) for r in rows}


def probed(stdout: str) -> list[list[int]]:
    """Last words of every `--probe`, in the order given."""
    return [
        [int(w, 16) for w in m.split()]
        for m in re.findall(r"^probe [^\n]*last \[([^\]]*)\]", stdout, re.M)
    ]


def as_float(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def db_error(word: int, law: float) -> float:
    return abs(20 * math.log10(as_float(word) / law))


def arm(ns: argparse.Namespace) -> int:  # pragma: no cover - needs local firmware
    import arm_edit_capture as ec
    import arm_sample_probe as sp
    import arm_sy_voice as sy
    import sty_apply_map as am
    import unicorn

    with zipfile.ZipFile(ns.ns4b) as archive:
        data = archive.read(ns.member)
    sty = next(c for c in sp.chunks(data) if c.tag == "sty")
    payload = data[sty.start : sty.start + sty.length]
    block_curves = curves(payload)
    if block_curves is None:
        raise SystemExit("this sample has no special release block")
    objects: list[int] = []
    load = sp.load_sample

    def load_and_note(emu, *args):  # noqa: ANN001, ANN202
        emu.uc.hook_add(
            unicorn.UC_HOOK_CODE,
            lambda *_: objects.append(emu.reg(0) - am.STRUCT),
            begin=0xC01D2988,
            end=0xC01D2988,
        )
        return load(emu, *args)

    sp.load_sample = load_and_note
    failed = 0
    for off in (None, PRESENT, ENABLE):
        sample = bytearray(data)
        if off is not None:
            sample[sty.start + off] = 0
        setup, _ = sy.boot_sample_rig(ns.code, ns.sram, ns.cache, bytes(sample))
        emu = setup.emu
        parsed = objects[-1] + am.STRUCT
        got = tuple(
            struct.unpack("<3I", bytes(emu.uc.mem_read(parsed + at, 12))) for at in CURVE_AT
        )
        lay = emu.read32(sp.SYNTH_LAYER_TABLE)
        ec.ast.call_preserving(emu, am.APPLY, lay + am.BLOCK, parsed, max_insns=5_000_000)
        emu.clear_messages()
        ec.ast.call_preserving(emu, SENDER, lay + am.BLOCK, max_insns=5_000_000)
        sent = {m.dm_word: m.word2 for m in emu.messages if (m.chip, m.core) == ("PNO", 2)}
        words = [sent.get(TABLE_DM + k) for k in range(WORDS)]
        if off is None:
            bad = sum(w != table_word(k, block_curves) for k, w in enumerate(words))
            print(f"curves {got} want {block_curves}; table: {bad} of {WORDS} words differ")
            failed += bad + (got != block_curves)
        else:
            # without the block the table is one constant word: no drop at any key
            print(f"byte {off} = 0: table words {sorted({hex(w) for w in words if w is not None})}")
            failed += len(set(words)) != 1
    return int(failed > 0)


def lle(ns: argparse.Namespace) -> int:  # pragma: no cover - needs local firmware
    import arm_sample_probe as sp
    import sample_follow_check as sfc
    import sample_pitch_census as spc

    program = ns.program.read_bytes()
    data = ns.sample.read_bytes()
    sty = next(c for c in sp.chunks(data) if c.tag == "sty")
    block = curves(data[sty.start : sty.start + sty.length])
    if block is None:
        raise SystemExit("this sample has no special release block")
    sfc.FIELDS["release"] = (ns.release_bit, 7)
    stored = sum(
        (program[i // 8] >> (7 - i % 8) & 1) << (6 - k)
        for k, i in enumerate(range(ns.release_bit, ns.release_bit + 7))
    )
    print(f"stored release knob {stored}")
    rates, failed = rate_bits(), 0
    with tempfile.TemporaryDirectory() as tmp:

        def play(knob: int, key: int, extra: tuple[str, ...], probes: list[str]) -> list[list[int]]:
            work = Path(tmp) / f"{knob}"
            if not work.exists():
                work.mkdir()
                patched = work / ns.program.name
                patched.write_bytes(sfc.patch(program, release=knob))
                spc.image_dir(ns.lle_dir, work / "img", patched)
            cmd = [str(ns.binary), "--dir", str(work / "img"), "--runs", "1", "--ticks", "3400"]
            cmd += ["--keep-boot-ports", "--volume", "127", "--master-clock"]
            cmd += ["--sample", str(ns.sample), "--sample-sty"]
            cmd += ["--note-on", f"2000:{key}:100", "--note-off", f"2600:{key}", *extra]
            for p in probes:
                cmd += ["--probe", p]
            done = subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=True)
            return probed(done.stdout)

        cases = [(k, 60) for k in (0, 53, 62, 66, 70, 75, 100, 127)]
        cases += [(53, k) for k in (36, 48, 76, 96)]
        for knob, key in cases:
            [(a_word, target, gain, coeff)] = play(knob, key, (), [f"pno2:{VOICE_DM:#x}:4"])
            a, b, offset = key_terms(key, block)
            law = level(position(a, offset, knob))
            ok = as_float(a_word) == a and coeff == rates[b] and db_error(target, law) < 0.013
            failed += not ok
            got = (as_float(a_word), as_float(target), as_float(gain))
            print(f"knob {knob:3} key {key:3}: A {got[0]:+.0f} target {got[1]:.6f}", end=" ")
            print(f"(law {law:.6f}) c {coeff:#010x} gain {got[2]:.6f}", "ok" if ok else "BAD")
        pedal = ("--cc", "2300:64:127")
        [(_, _, gain, _)] = play(53, 60, pedal, [f"pno2:{VOICE_DM:#x}:4"])
        print(f"pedal held: gain {as_float(gain)}")
        failed += as_float(gain) != 1.0
        words = []
        probes = [f"pno2:{LEVEL_DM - 64 + i:#x}:{min(8, 129 - i)}" for i in range(0, 129, 8)]
        for row in play(53, 60, (), probes):
            words += row
        worst = max(db_error(w, level(i - 64)) for i, w in enumerate(words))
        print(f"level law against {len(words)} words: largest error {worst:.4f} dB")
        failed += len(words) != 129 or worst >= 0.013
    return int(failed > 0)


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs local firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="command", required=True)
    a = sub.add_parser("arm")
    a.add_argument("code", type=Path)
    a.add_argument("sram", type=Path)
    a.add_argument("--cache", type=Path, required=True)
    a.add_argument("--ns4b", type=Path, required=True)
    a.add_argument("--member", required=True)
    a.set_defaults(run=arm)
    b = sub.add_parser("lle")
    b.add_argument("lle_dir", type=Path)
    b.add_argument("program", type=Path)
    b.add_argument("sample", type=Path)
    b.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    b.add_argument("--release-bit", type=int, default=RELEASE_BIT)
    b.set_defaults(run=lle)
    ns = ap.parse_args(argv)
    return ns.run(ns)


if __name__ == "__main__":
    sys.exit(main())
