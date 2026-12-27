#!/usr/bin/env python3
"""Capture the firmware words behind `VERIFIED` FX constants that no other test pins.

Writes `docs/research/data/fx-verified-words.csv` (derived numbers only, D128). The Rust unit
tests of the modules compare their constants with it (`fx/fx_verified_words.rs`).

    python tools/fx_verified_words.py FX/core1_sram.bin fx_core1.script \
        --analog analog.log --space space.log --mic mic.log --drive drive.csv --amp amp.log \
        --code bank0_code.bin --core2 core2.bin --pno1 pno1.bin --pno2 pno2.bin \
        --flam flam.log --vibe vibe.log --fade fade.log --pru pru.log --lag lag.log \
        --pump pump.log --calls calls.log

The logs are the outputs of `fx_delay_analog.py words`, `fx_delay_space.py words --unit 0`,
`arm_leslie_mic.py`, `fx_clients.py --units 3 --slots drive.csv --slot Leslie --window 600000` and
`fx_chain_install.py amp`. `--code` is the unpacked ARM `bank0_CODE`, `--core2`, `--pno1` and
`--pno2` are flat DSP images from `ns4_dsp_ldr.py --sram`. The other logs are the outputs of
`fx_delay_flam.py words`, `fx_delay_vibe.py words`, `pru_delay.py`, `fx_delay_loop_lag.py`,
`arm_pump_clock.py` and the block count table of the boot script. The first two files are
`ns4_dsp_ldr.py --sram` of the FX image and the boot message script of
`arm_bulk_tables.py capture`.
"""

from __future__ import annotations

import argparse
import ast
import csv
import io
import math
import re
import struct
import sys
from pathlib import Path

CSV = Path(__file__).resolve().parents[1] / "docs/research/data/fx-verified-words.csv"
#: `I1` of the delay context and of the synth unit 0 clean drive context in FX core 1
DELAY_CTX, CLEAN_CTX = 0xC1D0A, 0xB04D8
#: A-PAN row of Mod 1: the sine polynomial at `c[-0xB..-9]`, the smoothing pole at `c[-7]`
MOD1_ROW = 0xC1528
#: byte offset of the immediate of the DAC clip in the flat core 1 image (pc `0x121322`)
CLIP_AT = 0x242644
#: `I1` of the first compressor row in FX core 1
COMPRESSOR_CTX = 0xB0168
#: state pointer of the delay vibrato stage per unit (`fx_delay_vibe.py` `STATE`)
VIBE_STATE = {0: 0xC2368, 4: 0xC23BC}
#: the drive stage tables `A`, `B` and `C` in the flat core 1 image: word address and length
DRIVE_TABLES = (("a", 0xC08E9, 129), ("b", 0xC096A, 129), ("c", 0xC04E8, 1025))

Row = tuple[str, str, str]


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for byte in data:
        h = ((h ^ byte) * 0x100000001B3) % (1 << 64)
    return h


def hexword(word: int) -> str:
    return f"0x{word:08X}"


def image_rows(image: bytes) -> list[Row]:
    def dm(address: int) -> str:
        return hexword(struct.unpack_from("<I", image, 4 * address)[0])

    rows = [(f"mod1_poly_{k}", "image", dm(MOD1_ROW - 0xB + k)) for k in range(3)]
    rows.append(("mod1_k", "image", dm(MOD1_ROW - 7)))
    for name, off in (("meter_decay", 0xB), ("ratio_k", 0xE), ("ratio_hi", 0x24),
                      ("ratio_lo", 0x25)):  # fmt: skip
        rows.append((f"delay_{name}", "image", dm(DELAY_CTX + off)))
    rows.append(("cmp_limiter_threshold", "image", dm(COMPRESSOR_CTX - 0x18)))
    # a 32 bit immediate of a 48 bit instruction: upper half first, both little endian
    high, low = struct.unpack_from("<2H", image, CLIP_AT)
    rows.append(("master_clip", "image", hexword(high << 16 | low)))
    for name, address, n in DRIVE_TABLES:
        digest = fnv1a64(image[4 * address : 4 * (address + n)])
        rows.append((f"drive_table_{name}_fnv", "image", f"0x{digest:016X}"))
    return rows


def script_rows(script: str) -> list[Row]:
    words: dict[int, int] = {}
    for line in script.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[0] == "0":
            words[int(parts[1], 16)] = int(parts[2], 16)
    names = ("output_bound", "g1_scale", "g2_slope", "g2_offset")
    return [
        (f"clean_{name}", "boot", hexword(words[CLEAN_CTX - 0x11 + k]))
        for k, name in enumerate(names)
    ]


def analog_rows(log: str) -> list[Row]:
    got: dict[int, dict[int, str]] = {}
    for line in log.splitlines():
        if line.startswith("unit "):
            unit = int(line.split()[1])
            got[unit] = {int(o): v for o, v in re.findall(r"c\[(-?\d+)\]=(\S+)", line)}
    return [
        ("analog_pole_synth", "arm", got[0][1]),
        ("analog_pole_piano", "arm", got[4][1]),
        ("analog_time_pole_organ", "arm", got[3][25]),
    ]


def space_rows(log: str) -> list[Row]:
    pattern = re.compile(
        r"unit 0 type (\d+): delays (\[\[.*?\]\]), g ([\d.]+)/-[\d.]+, wet/dry ([\d.]+)/([\d.]+)"
    )
    rows: list[Row] = []
    for match in pattern.finditer(log):
        ty = int(match[1]) - 10
        if ty == 0:
            for side, values in zip("lr", ast.literal_eval(match[2]), strict=True):
                rows += [(f"space_delay_{side}{k}", "arm", str(v)) for k, v in enumerate(values)]
            rows.append(("space_gain", "arm", match[3]))
        rows += [(f"space_wet_{ty}", "arm", match[4]), (f"space_dry_{ty}", "arm", match[5])]
    return rows


def leslie_rows(mic: str, drive: str) -> list[Row]:
    mics = sorted({int(a, 16) for a in re.findall(r"'0x([0-9a-f]+)': ", mic)})
    # each message carries a stereo pair: `dm_word` and the word after it
    bases = sorted(
        {int(r["dm_word"], 16) for r in csv.DictReader(io.StringIO(drive))
         if r["id"] == "Edt_OrgCom_kEffectsLeslieDrv"}
    )  # fmt: skip
    drives = [b + k for b in bases for k in (0, 1)]
    return [(f"leslie_mic_{k}", "arm", hexword(a)) for k, a in enumerate(mics)] + [
        (f"leslie_drive_{k}", "arm", hexword(a)) for k, a in enumerate(drives)
    ]


def amp_rows(log: str) -> list[Row]:
    """One hash over both sets of every complete case, in case order (no table is committed)."""
    rows: list[bytes] = []
    case, words = None, {}
    for line in [*log.splitlines(), "case end:"]:
        if line.startswith("case "):
            sets = [*range(0xB060B, 0xB0610), *range(0xB0614, 0xB0619)]
            if case is not None and all(a in words for a in sets):
                rows.append(b"".join(struct.pack("<I", words[a]) for a in sets))
            case, words = line.split()[1].rstrip(":"), {}
        elif match := re.match(r"\s+DM 0x([0-9a-f]+) = 0x([0-9a-f]+)", line):
            words[int(match[1], 16)] = int(match[2], 16)
    return [fnv_row("amp_iir_fnv", "arm", b"".join(rows))] if rows else []


#: offsets in `bank0_CODE` of OS v1.66
Q_AT, DIVISION_AT, RATIO_AT, TIME_AT = 0x2F970C, 0x2B9800, 0x2B9A00, 0x2B8C44
NAMES_AT, NAMES, CODE_BASE = 0x2CD2BC, 15, 0xC0000000
#: entries of the resonance table that are recorded (the formula has two parameters)
Q_SAMPLES = (0, 1, 2, 32, 64, 96, 126, 127)
#: FX core 2 tables of the Mod 2 routines: name, word address, length
MOD2_TABLES = (("ens", 0xC0BD4, 1025), ("phas", 0xE3D81, 258))
#: piano vibrato row of FX core 1 (Mod 2 type 6) and the DSP gain ladder of PNO core 2
VIBE_ROW, LADDER = 0xC17A0, 0xB05EB


def u32s(data: bytes, offset: int, n: int) -> tuple[int, ...]:
    return struct.unpack_from(f"<{n}I", data, offset)


def fnv_row(name: str, source: str, data: bytes) -> Row:
    return (name, source, f"0x{fnv1a64(data):016X}")


def code_rows(code: bytes) -> list[Row]:
    q = u32s(code, Q_AT, 128)
    rows = [(f"q_{i}", "arm", hexword(q[i])) for i in Q_SAMPLES]
    rows.append(fnv_row("sync_division_fnv", "arm", code[DIVISION_AT : DIVISION_AT + 512]))
    rows.append(fnv_row("sync_ratio_fnv", "arm", code[RATIO_AT : RATIO_AT + 4 * 17]))
    rows.append(fnv_row("delay_time_table_fnv", "arm", code[TIME_AT : TIME_AT + 2 * 1501]))
    for i, pointer in enumerate(u32s(code, NAMES_AT, NAMES)):
        start = pointer - CODE_BASE
        text = code[start : code.index(0, start)].decode("ascii")
        rows.append((f"reverb_name_{i}", "arm", text))
    return rows


def dsp_rows(core1: bytes, core2: bytes, pno2: bytes) -> list[Row]:
    rows = [
        fnv_row(f"mod2_table_{name}_fnv", "image", core2[4 * a : 4 * (a + n)])
        for name, a, n in MOD2_TABLES
    ]
    for off in (-0x20, -5, -4, -1, 0, 2):
        word = u32s(core1, 4 * (VIBE_ROW + off), 1)[0]
        rows.append((f"vibe_image_{off}", "image", hexword(word)))
    ladder = struct.unpack_from("<354f", pno2, 4 * LADDER)
    step = 20 * math.log10(ladder[-1] / ladder[0]) / (len(ladder) - 1)
    rows.append(("ladder_step_db", "image", f"{step:.7f}"))
    return rows


def vibe_boot_rows(script: str) -> list[Row]:
    """Static sweep words of the delay vibrato in the boot script, piano and synth units."""
    words: dict[int, int] = {}
    for line in script.splitlines():
        parts = line.split()
        if len(parts) >= 3 and parts[0] == "0":
            words[int(parts[1], 16)] = int(parts[2], 16)
    rows: list[Row] = []
    for unit, state in (("synth", VIBE_STATE[0]), ("piano", VIBE_STATE[4])):
        for name, off in (("gain", -26), ("centre", -25), ("damping", -23)):
            if state + off in words:
                rows.append((f"vibe_{unit}_{name}", "boot", hexword(words[state + off])))
    return rows


def log_rows(flam: str, vibe: str, fade: str, pru: str, lag: str) -> list[Row]:
    rows: list[Row] = []
    for unit, ty, frames in re.findall(r"unit (\d+) type (\d+): (\d+) frames", flam):
        rows.append((f"flam_frames_{unit}_{ty}", "arm", frames))
    for ty, step, offset in re.findall(r"type (\d): step (0x\w+), right offset (0x\w+)", vibe):
        rows += [(f"vibe_step_{ty}", "arm", step), (f"vibe_offset_{ty}", "arm", offset)]
    shape = re.findall(r"shape (0x\w+)", vibe)
    rows += [("vibe_shape", "arm", shape[0])] if shape else []
    calls, weight = re.findall(r"calls +(\d+): weight +(\d+)", fade)[0]
    full = re.findall(r"calls +1100: weight +(\d+)", fade)[0]
    rows.append(("fade_organ_step", "lle", str(int(weight) // int(calls))))
    rows.append(("fade_full", "lle", full))
    rows.append(("fade_pru_step", "arm", re.findall(r"mode 0: record \d+ step (\d+)", pru)[0]))
    rows.append(("pru_time_pole", "arm", re.findall(r"mode 1: record \d+ step (\d+)", pru)[0]))
    ticks = re.findall(r"\[0, \d+, (\d+)\] ticks later", pru)
    if ticks:
        rows.append(("fade_spacing_ticks", "arm", ticks[0]))
    blocks = re.findall(r"taps of (\d+) block", lag)
    rows.append(("delay_loop_blocks", "lle", blocks[0]))
    return rows


#: PNO core 1 words of the Leslie ring contexts (left, right): pointer and base, second pointer
#: and base, ring length, second length
RING_WORDS = (("ring_base", (0xE3594, 0xE319C)), ("second_base", (0xE3596, 0xE319E)),
              ("ring_len", (0xE3582,)), ("second_len", (0xE358B,)))  # fmt: skip


def ring_rows(pno1: bytes) -> list[Row]:
    rows: list[Row] = []
    for name, addresses in RING_WORDS:
        for side, address in enumerate(addresses):
            word = u32s(pno1, 4 * address, 1)[0]
            rows.append((f"leslie_{name}_{side}", "image", hexword(word)))
            rows.append((f"leslie_{name}_{side}_at", "image", hexword(address)))
    return rows


def run_rows(pump: str, calls: str) -> list[Row]:
    """PNO clock step per pass (LLE run) and the DSP block counts per unit (boot script)."""
    rows = [
        (f"pump_step_{int(r1, 16):x}", "lle", str(int(float(step))))
        for r1, step in re.findall(r"R1 (0x\w+) step/pass ([\d.]+)", pump)
    ]
    for unit in ("organ", "piano", "synth"):
        line = next(ln for ln in calls.splitlines() if ln.startswith("A-PAN") and f" {unit} " in ln)
        rows.append((f"blocks_{unit}", "boot", re.findall(r": (\d+)", line)[0]))
    return rows


def render(rows: list[Row]) -> str:
    return "name,source,value\n" + "".join(",".join(r) + "\n" for r in rows)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("core1", type=Path)
    ap.add_argument("script", type=Path)
    for name in (
        "analog",
        "space",
        "mic",
        "drive",
        "amp",
        "code",
        "core2",
        "pno2",
        "flam",
        "vibe",
        "fade",
        "pru",
        "lag",
        "pno1",
        "pump",
        "calls",
    ):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--check", action="store_true", help="fail if the committed CSV differs")
    args = ap.parse_args(argv)
    rows = (
        image_rows(args.core1.read_bytes())
        + script_rows(args.script.read_text())
        + analog_rows(args.analog.read_text())
        + space_rows(args.space.read_text())
        + leslie_rows(args.mic.read_text(), args.drive.read_text())
        + amp_rows(args.amp.read_text())
        + code_rows(args.code.read_bytes())
        + dsp_rows(args.core1.read_bytes(), args.core2.read_bytes(), args.pno2.read_bytes())
        + vibe_boot_rows(args.script.read_text())
        + log_rows(*(getattr(args, n).read_text() for n in ("flam", "vibe", "fade", "pru", "lag")))
        + ring_rows(args.pno1.read_bytes())
        + run_rows(args.pump.read_text(), args.calls.read_text())
    )
    if args.check:
        same = CSV.read_text() == render(rows)
        print("up to date" if same else "stale")
        return 0 if same else 1
    CSV.write_text(render(rows), newline="\n")
    print(f"{len(rows)} rows")
    return 0


if __name__ == "__main__":
    sys.exit(main())
