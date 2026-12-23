"""The Synth LFO of the firmware: wave routines, phase generator, S&H and Master Clock division.

`dsp` runs the five wave routines of ORG core 2 in the SHARC oracle and the phase generator of
PNO core 1 in the whole-pass oracle, and compares both with the model below. `clock` edits the
LFO rate with Master Clock sync on and off in the ARM harness and compares the multiplier words.
Evidence: `docs/research/synth-lfo-law.md`.

    python tools/synth_lfo_law.py dsp --org target/dsp/dsp_image_2_ORG.d/core2_sram.bin \
        --pno target/dsp/dsp_image_1_PNO.d/core1_sram.bin
    python tools/synth_lfo_law.py clock --code target/fw_unpacked/bank0_CODE.bin \
        --sram target/fw_unpacked/bank0_SRAM.bin
"""

from __future__ import annotations

import argparse
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import synth_adr_oracle as adr

# VERIFIED (ARM `kLFOWave` writes of `DM(0xC13A6)`): routine of each stored wave value.
ROUTINES = (0x12538C, 0x12539E, 0x1253A7, 0x1253AE, 0x1253BA)
WAVES = ("triangle", "saw down", "saw up", "square", "s&h")
# Record 0 of the LFO pass: routine pointer, offset, smoothing coefficient; the phase and S&H
# inputs of lane x of LFO 0; its float output.
RECORD, OFFSET, COEF = 0xC13A6, 0xC13A9, 0xC13AA
PHASE_IN, STATE_IN, OUT = 0xB00C8, 0xB00CE, 0xC1E34
# PNO core 1 generator words of lane x of LFO 0: increment, multiplier, source pointer,
# accumulator, S&H state; the two ping-pong output buffers in core 2's window.
INC, MULT, SOURCE, ACC, STATE = 0xB00F8, 0xB010A, 0xB00F2, 0xB00FE, 0xB0110
BUFFERS = (0xA2B00C8, 0xA2C00C8)
LCG_MULT, LCG_INC = 0x0BB38435, 0x3619636B
# VERIFIED (`dsp`, image words from `DM(0xB0110)`): the S&H states of lanes x and y of the three
# LFOs before their first draw. The engine uses lane x (`SH_SEEDS`).
SEEDS = (0x1267, 0x1268, 0x1269, 0x126A, 0x126B, 0x126C)
SEED = SEEDS[0]
# VERIFIED (`clock`): the multiplier of each of the 17 divisions, `4/1` to `1/64`.
MULTIPLIERS = (2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512)
TOLERANCE = 1e-6
MASK = 0xFFFFFFFF


def signed(word: int) -> int:
    """A 32-bit word as `int32`."""
    word &= MASK
    return word - (1 << 32) if word >= 1 << 31 else word


def wave(shape: int, phase: int, state: int = 0) -> float:
    """The routine output for a stored wave value `0..4`, a `uint32` phase and an S&H state."""
    unit = 2.0**-31
    if shape == 0:
        return 2.0 * abs(signed(phase + 0x40000000) * unit) - 1.0
    if shape == 1:
        return -signed(phase + 0x80000000) * unit
    if shape == 2:
        return signed(phase + 0x80000000) * unit
    if shape == 3:
        return signed(phase) * unit - signed(phase + 0x80000000) * unit
    return signed(state) * unit


def lcg(state: int) -> int:
    """One S&H draw."""
    return (state * LCG_MULT + LCG_INC) & MASK


def generator(inc: int, mult: int, passes: int, state: int) -> list[tuple[int, int]]:
    """`(phase, S&H state)` of every pass from a cleared accumulator. A new state is drawn when
    `phase + 0x80000000` falls as a signed word, which is when the phase passes zero."""
    acc, previous, out = 0, 0, []
    for _ in range(passes):
        acc = (acc + inc) & MASK
        phase = (acc * mult) & MASK
        current = signed(phase + 0x80000000)
        if current < previous:
            state = lcg(state)
        previous = current
        out.append((phase, state))
    return out


def rate_bin(raw: int) -> int:
    """The division of a stored rate value `0..127` while Master Clock sync is on."""
    return 17 * raw // 128


def beats(division: int) -> float:
    """Quarter-note beats of one LFO cycle."""
    return 32.0 / MULTIPLIERS[division]


def as_float(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & MASK))[0]


def parse_dump(text: str) -> tuple[int, ...]:
    """The words of the `DM(0x...): a b c` line that `sharc-pass --dump` prints."""
    line = next(line for line in text.splitlines() if line.startswith("DM("))
    return tuple(int(word, 16) for word in line.split(":", 1)[1].split())


def run_seeds(sharc_pass: str, image: str, passes: int) -> tuple[int, ...]:
    """The six S&H states after `passes` passes."""  # pragma: no cover - needs the firmware
    cmd = [sharc_pass, image, "--passes", str(passes), "--quiet"]
    cmd += ["--dump", f"{STATE:#x}:{len(SEEDS)}"]
    return parse_dump(subprocess.run(cmd, capture_output=True, check=True, text=True).stdout)


def run_wave(sharc_org: str, image: str, shape: int, phase: int, state: int) -> float:
    """One routine of ORG core 2 with offset and smoothing cleared."""  # pragma: no cover
    rows = adr.run_script(
        sharc_org,
        image,
        2,
        pre={
            RECORD: ROUTINES[shape],
            OFFSET: 0,
            COEF: 0,
            PHASE_IN: phase,
            STATE_IN: state,
        },
        bufs=[f"{OUT:#x}:1:f32"],
    )
    return as_float(rows[(1, 0)][0])


def run_generator(
    sharc_pass: str, image: str, inc: int, mult: int, passes: int
) -> list[tuple[int, int]]:  # pragma: no cover - needs the local firmware image
    """`(phase, S&H state)` of LFO 0 as PNO core 1 writes them to core 2."""
    with tempfile.TemporaryDirectory() as tmp:
        files = [Path(tmp) / f"b{i}.bin" for i in range(2)]
        cmd = [sharc_pass, image, "--passes", str(passes), "--quiet"]
        for addr, word in ((INC, inc), (MULT, mult), (SOURCE, ACC), (ACC, 0)):
            cmd += ["--poke", f"0:{addr:#x}={word:#x}"]
        for addr, path in zip(BUFFERS, files, strict=True):
            cmd += ["--rec", f"{addr:#x}:7:{path}"]
        subprocess.run(cmd, capture_output=True, check=True)
        words = [struct.unpack(f"<{7 * passes}I", f.read_bytes()) for f in files]
    return [(words[i % 2][7 * i], words[i % 2][7 * i + 6]) for i in range(passes)]


def check_dsp(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the firmware
    worst = 0.0
    phases = (0, 0x12345678, 0x40000000, 0x7FFFFFFF, 0x80000000, 0xC0000001, 0xFFFF0000)
    for shape, name in enumerate(WAVES):
        errs = [
            abs(
                run_wave(ns.sharc_org, ns.org, shape, p, p ^ 0x5A5A5A5A)
                - wave(shape, p, p ^ 0x5A5A5A5A)
            )
            for p in phases
        ]
        worst = max(worst, *errs)
        print(f"wave {shape} {name}: {len(errs)} phases, worst {max(errs):.2e}")
    before = run_seeds(ns.sharc_pass, ns.pno, 0)
    after = run_seeds(ns.sharc_pass, ns.pno, 1)
    mismatches = sum(a != b for a, b in zip(before, SEEDS, strict=True))
    mismatches += sum(a != lcg(b) for a, b in zip(after, SEEDS, strict=True))
    print(f"seeds: {len(SEEDS)} lanes before and after one pass, {mismatches} mismatches")
    for inc, mult in ((0x30000000, 3), (0x05000000, 1), (0x00100000, 512)):
        got = run_generator(ns.sharc_pass, ns.pno, inc, mult, 200)
        want = generator(inc, mult, 200, SEED)
        bad = sum(a != b for a, b in zip(got, want, strict=True))
        mismatches += bad
        print(f"inc {inc:#x} x{mult}: {len(set(s for _, s in got))} S&H values, {bad} mismatches")
    return 0 if worst <= TOLERANCE and mismatches == 0 else 1


def check_clock(ns: argparse.Namespace) -> int:  # pragma: no cover - needs the booted firmware
    import arm_edit_capture as cap
    import arm_emu as ae
    import arm_steady as ast

    emu, blob = cap.settled_emulator(Path(ns.code), Path(ns.sram), Path(ns.cache))
    if not any(b <= cap.SCRATCH <= e for b, e, _ in emu.uc.mem_regions()):
        emu.uc.mem_map(cap.SCRATCH, ae.PAGE)
    params = {p.name: p for p in cap.load_params(Path(ns.params), "Edt_Syn_kLFO")}
    rate, enable = params["Edt_Syn_kLFORateClkDiv"], params["Edt_Syn_kLFOClkEnable"]
    store = next(
        s
        for s in cap.first_store_per_layer(cap.find_stores(emu))
        if cap.value_cell(emu, s.address, rate.edit_id) is not None
    )

    def multiplier(param, value: int, last: int) -> int:
        during, later, _ = cap.apply_value(
            emu, store.address, param.edit_id, cap.cell_word(param, value, "q16"), 20000
        )
        return next((m.word2 for m in reversed(during + later) if m.dm_word == MULT), last)

    bad = 0
    for raw in range(128):
        ast.restore(emu, blob)
        emu.install_dsp_ports()
        last = multiplier(enable, 1, 0)
        last = multiplier(rate, raw, last)
        off = multiplier(enable, 0, last)
        if (last, off) != (MULTIPLIERS[rate_bin(raw)], 1):
            bad += 1
            print(f"raw {raw}: sync multiplier {last}, free multiplier {off}")
    print(f"128 rate values, {bad} mismatches")
    return 0 if bad == 0 else 1


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - thin CLI
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    dsp = sub.add_parser("dsp")
    dsp.add_argument("--org", required=True)
    dsp.add_argument("--pno", required=True)
    dsp.add_argument("--sharc-org", default="target/release/sharc-org")
    dsp.add_argument("--sharc-pass", default="target/release/sharc-pass")
    clock = sub.add_parser("clock")
    clock.add_argument("--code", required=True)
    clock.add_argument("--sram", required=True)
    clock.add_argument("--cache", default="target/settled.snap")
    clock.add_argument("--params", default="docs/research/arm-edit-params.csv")
    ns = ap.parse_args(argv)
    return check_dsp(ns) if ns.cmd == "dsp" else check_clock(ns)


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
