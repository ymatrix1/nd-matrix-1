#!/usr/bin/env python3
"""Mod 2 words of each DSP unit (organ, piano, synth) against the native ports.

`words` reads every unit's Mod 2 context for `kFx2Type` 0 to 11 from the booted firmware (image
row under the boot messages plus the ARM's messages of the type switch) and checks that the organ
unit's equals the piano unit's, and that the port's synth export (`fx_live_install .. synth`)
differs from its piano export exactly where the firmware's units differ. `laws` checks the doubled
delay words of the synth port at every value of a dense capture (`fx_mod2_dense.py`). `null`
installs the synth export in the SHARC oracle and compares it with the native synth stage at twice
the frame rate. Method and results: `docs/research/fx-mod2-unit-port.md`.

    uv run --with unicorn python tools/fx_mod2_unit_port.py words CODE.bin SRAM.bin --cache SNAP
    python tools/fx_mod2_unit_port.py laws ORGAN.csv PIANO.csv SYNTH.csv
    python tools/fx_mod2_unit_port.py null target/sram/core1_sram.bin

`words` also reads the flat SRAM images (`ns4_dsp_ldr.py --sram`) and boot scripts
(`arm_bulk_tables.py capture`) of the FX and PNO chips. All modes but `words` without the port
check need `cargo build --release -p nord-tools --bin fx_live_install --bin fx_live_native`, and
`null` also `cargo build --release -p nord-sharc --bin sharc-fxlive`. Only derived numbers are
printed; no firmware or audio content.
"""

from __future__ import annotations

import argparse
import csv
import functools
import math
import struct
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fx_mod2_variation as var
import fx_mod_call_rate as mcr
import fx_oracle_live as live

#: context `I1` of every unit's Mod 2 row per `kFx2Type` (type switch messages of the ARM)
BASES = {
    "organ": (0xE09A0, 0xE0A18, 0xE0958, 0xE0958, 0xE0F80, 0xE0FEC,
              0xE1118, 0xE1118, 0xE0F1C, 0xE0F1C, 0xE0E88, 0xE0E88),
    "piano": (0xB0348, 0xB0432, 0xB024C, 0xB024C, 0xC13A4, 0xC14B8,
              0xC17A0, 0xC17A0, 0xC129E, 0xC129E, 0xC1174, 0xC1174),
    "synth": (0xB0294, 0xB03C0, 0xB01E0, 0xB01E0, 0xC1302, 0xC1410,
              0xC16FE, 0xC16FE, 0xC1208, 0xC1208, 0xC1096, 0xC1096),
}  # fmt: skip
#: unit kinds and their index in the ARM's unit list
UNITS = {"organ": 3, "piano": 4, "synth": 0}
OFFSETS = range(-0x20, 0x26)
#: the block count word of each type's routine: the port sets 2, the synth unit's own count
BLOCKS = dict(enumerate((27, 4, 2, 2, 9, 2, 20, 20, 17, 17, 33, 33)))
#: words the type's routine does not read, so a difference has no effect
UNREAD = {0: {28, 32, 33, 34}, 2: {21}, 3: {21}}
#: the one read word the organ unit has of its own: the second channel output gain of `SPIN`
ORGAN_OPEN = {10: {35}, 11: {35}}
#: law written delay words the synth unit doubles (`fw_mod2_unit::doubled_laws` and `CHOR`)
DOUBLED = {2: (-16, -15), 3: (-16, -15), 4: (-30, -29), 5: (-28, -27), 8: (2, 3, 4), 9: (2, 3, 4)}
#: smoother states of the `CHOR` routines: the port starts them on their targets, a context read
#: at a type switch holds them on the way there
SMOOTHED = {4: {-27, -26, -1, 0, 2, 3}, 5: {-26, -25, -5, -4}}
PHAS_POINTER = 0x1A
PHAS_WORDS = 129
RATE, AMOUNT = 64, 64


def is_pointer(word: int) -> bool:
    """A DM address the ARM allocates (ring, self or table pointer)."""
    return 0x90000 <= word < 0x100000


def as_float(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0]


def organ_differences(ty: int, organ: dict[int, int], piano: dict[int, int]) -> list[int]:
    """Offsets where the organ unit's read words differ from the piano unit's.

    The law written delay words hold each unit's own stored parameters at a type switch, so they
    are compared at equal values by `laws` instead.
    """
    skip = UNREAD.get(ty, set()) | set(DOUBLED.get(ty, ()))
    return [
        o
        for o in sorted(piano)
        if o not in skip
        and organ[o] != piano[o]
        and not (is_pointer(organ[o]) and is_pointer(piano[o]))
    ]


def synth_violations(
    ty: int,
    fw_piano: dict[int, int],
    fw_synth: dict[int, int],
    port_piano: dict[int, int],
    port_synth: dict[int, int],
) -> list[int]:
    """Offsets where the port's synth export does not follow the firmware's units.

    Where the units agree the two exports have to agree; where they differ the synth export holds
    the synth unit's word, or (law words, written for other parameter values than the capture's)
    twice the piano export's.
    """
    variation = var.VARIATIONS[ty].words if ty in var.VARIATIONS else {}
    skip = UNREAD.get(ty, set()) | SMOOTHED.get(ty, set()) | set(variation) | {BLOCKS[ty]}
    bad = []
    for o in sorted(port_piano):
        if o in skip or o not in fw_piano:
            continue
        p, s = fw_piano[o], fw_synth[o]
        if is_pointer(p) and is_pointer(s):
            continue
        if o in DOUBLED.get(ty, ()):
            ok = port_synth[o] == doubled(port_piano[o])
        elif p == s:
            ok = port_synth[o] == port_piano[o]
        else:
            ok = port_synth[o] == s
        if not ok:
            bad.append(o)
    return bad


def doubled(word: int) -> int:
    """The float word of twice the float word `word`."""
    return struct.unpack("<I", struct.pack("<f", 2.0 * as_float(word)))[0]


def parse_install(text: str) -> tuple[int, dict[int, int]]:
    """`I1` and the `address: word` map of a `fx_live_install` print."""
    lines = text.splitlines()
    i1 = int(lines[0].split()[3], 16)
    return i1, {int(a, 16): int(w, 16) for a, w in (ln.split() for ln in lines[1:])}


def port_words(
    release: Path, ty: int, synth: bool, rate: int = RATE, amount: int = AMOUNT
) -> tuple[int, dict[int, int]]:
    cmd = [str(release / "fx_live_install"), "2", str(ty), str(rate), str(amount)]
    out = subprocess.run(
        cmd + (["synth"] if synth else []), capture_output=True, text=True, check=True
    )
    return parse_install(out.stdout)


def context(port: tuple[int, dict[int, int]]) -> dict[int, int]:
    """The context words of a port export by offset from `I1`."""
    i1, words = port
    return {o: words[i1 + o] for o in OFFSETS if i1 + o in words}


def table_matches(image: bytes, address: int, port: tuple[int, dict[int, int]]) -> bool:
    """Whether the `PHAS` table the firmware points at equals the one the port points at."""
    i1, words = port
    start = words[i1 + PHAS_POINTER]
    firmware = struct.unpack_from(f"<{PHAS_WORDS}I", image, 4 * address)
    return list(firmware) == [words[start + k] for k in range(PHAS_WORDS)]


def switch_words(send, ty: int, noise: set, what: str) -> dict[int, int]:
    """`address: word` of the messages of a switch to `ty`; a faulting ARM call raises."""
    return dict(var.captured_steps(send, [ty], noise, what)[0])


def cmd_words(args: argparse.Namespace) -> int:
    import arm_edit_capture as cap
    import arm_steady as ast
    import fx_clients as fc

    emu, blob = fc.fx_snapshot(args.code, args.sram, args.cache)
    names = {
        "Edt_OrgCom_kEffectsLeslieEnable",
        "Edt_PnoCom_kEffectsSectionModePno_private",
        "Edt_SynCom_kEffectsSectionModeSyn_private",
    }
    params = {p.name: p for p in cap.load_params(args.params, "Edt_")}
    units = {u.index: u for u in fc.find_units(emu, {n: params[n].edit_id for n in names})}
    noise = cap.baseline_keys(emu)
    edit_id = params["Edt_Effects_kFx2Type"].edit_id
    chips = {
        "organ": (args.pno_sram.read_bytes(), var.script_words(args.pno_script.read_text())),
        "piano": (args.fx_sram.read_bytes(), var.script_words(args.fx_script.read_text())),
    }
    chips["synth"] = chips["piano"]

    def apply(address: int, value: int):
        return cap.apply_value(emu, address, edit_id, value, 2_000_000)

    bad = 0
    for ty in range(12):
        fw = {}
        for kind, index in UNITS.items():
            ast.restore(emu, blob)
            emu.install_dsp_ports()
            send = functools.partial(apply, units[index].address)
            sent = switch_words(send, ty, noise, f"type {ty} {kind}")
            image, boot = chips[kind]
            base = BASES[kind][ty]
            fw[kind] = {o: sent.get(base + o, var.power_on(image, boot, base + o)) for o in OFFSETS}
        organ = organ_differences(ty, fw["organ"], fw["piano"])
        open_words = sorted(ORGAN_OPEN.get(ty, set()))
        piano_port = port_words(args.release, ty, False)
        synth_port = port_words(args.release, ty, True)
        synth = synth_violations(
            ty, fw["piano"], fw["synth"], context(piano_port), context(synth_port)
        )
        tables = ""
        if ty == 0:
            ok = all(
                table_matches(chips[k][0], fw[k][PHAS_POINTER], port)
                for k, port in (("piano", piano_port), ("synth", synth_port))
            )
            bad += not ok
            tables = f", tables match {ok}"
        bad += organ != open_words or bool(synth)
        print(f"type {ty:2}: organ differs at {organ}, synth port violations {synth}{tables}")
    return 1 if bad else 0


def dense_values(
    path: Path, ty_bases: tuple[int, ...]
) -> dict[tuple[int, str, int], dict[int, int]]:
    """`(type, Amt or Rate, offset) -> {parameter value: word}` of one unit's dense capture."""
    out: dict[tuple[int, str, int], dict[int, int]] = {}
    with path.open(newline="") as f:
        for r in csv.DictReader(f):
            if r["stage"] == "type":
                continue
            ty = int(r["type"])
            kind = "Rate" if r["id"].endswith("Rate") else "Amt"
            offset = int(r["dm_word"], 16) - ty_bases[ty]
            out.setdefault((ty, kind, offset), {})[int(r["value"])] = int(r["word"], 16)
    return out


def law_errors(
    captured: dict[tuple[int, str, int], dict[int, int]],
    port: Callable[[int, int, int], dict[int, int]],
) -> tuple[int, float]:
    """Number of values compared and the worst relative error of the doubled delay words.

    `port(type, rate, amount)` gives the context words by offset.
    """
    count, worst = 0, 0.0
    for (ty, kind, offset), values in sorted(captured.items()):
        if offset not in DOUBLED.get(ty, ()):
            continue
        for v, word in values.items():
            got = as_float(
                port(ty, v if kind == "Rate" else RATE, v if kind == "Amt" else AMOUNT)[offset]
            )
            want = as_float(word)
            worst = max(worst, abs(got - want) / max(abs(got), abs(want), 1.0))
            count += 1
    return count, worst


def law_words(release: Path, synth: bool, ty: int, rate: int, amount: int) -> dict[int, int]:
    """The port's context words by offset at `rate` and `amount`."""
    return context(port_words(release, ty, synth, rate, amount))


def cmd_laws(args: argparse.Namespace) -> int:
    bad = 0
    captures = (
        ("organ", args.organ, False),
        ("piano", args.piano, False),
        ("synth", args.synth, True),
    )
    for kind, path, synth in captures:
        captured = dense_values(path, BASES[kind])
        count, worst = law_errors(
            captured,
            functools.partial(law_words, args.release, synth),
        )
        bad += not count or worst > args.tolerance
        print(f"{kind}: {count} delay words, worst relative error {worst:.1e}")
    return 1 if bad else 0


def worse(worst: float, null_db: float) -> float:
    """The higher of two nulls; a NaN (silent or non-finite output) is the worst there is."""
    return math.inf if math.isnan(null_db) else max(worst, null_db)


def cmd_null(args: argparse.Namespace) -> int:
    work = Path(tempfile.mkdtemp(prefix="modunit_"))
    x = 0.2 * np.random.default_rng(3).standard_normal((mcr.LEAD + mcr.FRAMES, 2))
    x = x.astype(np.float32)
    x[: mcr.LEAD] = 0
    live.write_wav(work / "in.wav", x)
    passes = (mcr.LEAD + mcr.FRAMES) // 4
    print("type  synth port  piano port   (null dB against the oracle with the synth words)")
    worst = -np.inf
    for ty in range(12):
        i1, words = port_words(args.release, ty, True, mcr.RATE, mcr.AMOUNT)
        install = list(words.items())
        extra = []
        if ty in var.VARIATIONS:
            install = var.patched(install, i1, ty)
            extra = ["--variation-words"]
        pc = int(
            subprocess.run(
                [str(args.release / "fx_live_install"), "2", str(ty), "64", "64", "synth"],
                capture_output=True, text=True, check=True,
            ).stdout.split()[1],
            16,
        )  # fmt: skip
        (work / "w.script").write_text(live.script_text(install + live.install(pc, i1)))
        mcr.oracle(args, work, passes, ["--wav", str(work / "oracle.wav")])
        own = var.null_one(args, work, ty, ["--synth-unit", *extra])
        other = var.null_one(args, work, ty, extra)
        worst = worse(worst, own)
        print(f"{ty:4} {own:11.1f} {other:11.1f}")
    return 1 if worst > args.limit else 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--release", type=Path, default=live.REPO / "target" / "release")
    sub = ap.add_subparsers(dest="command", required=True)
    w = sub.add_parser("words")
    w.add_argument("code", type=Path, help="bank0_CODE.bin")
    w.add_argument("sram", type=Path, help="bank0_SRAM.bin")
    w.add_argument("--cache", type=Path, required=True, help="settled emulator snapshot")
    w.add_argument("--params", type=Path, default=live.REPO / "docs/research/arm-edit-params.csv")
    target = live.REPO / "target"
    w.add_argument("--fx-sram", type=Path, default=target / "sram/core1_sram.bin")
    w.add_argument("--pno-sram", type=Path, default=target / "sram_pno/core1_sram.bin")
    w.add_argument("--fx-script", type=Path, default=target / "bulk/fx_core1.script")
    w.add_argument("--pno-script", type=Path, default=target / "bulk/pno_core1.script")
    laws = sub.add_parser("laws")
    laws.add_argument("organ", type=Path, help="dense capture of the organ unit (--units 3)")
    laws.add_argument("piano", type=Path, help="dense capture of the piano unit (--units 4)")
    laws.add_argument("synth", type=Path, help="dense capture of the synth unit (--units 0)")
    laws.add_argument("--tolerance", type=float, default=5e-5)
    n = sub.add_parser("null")
    n.add_argument("image", help="FX Core 1 flat SRAM image (ns4_dsp_ldr.py --sram)")
    n.add_argument("--limit", type=float, default=-55.0, help="worst null accepted, dB")
    args = ap.parse_args(argv)
    return {"words": cmd_words, "laws": cmd_laws, "null": cmd_null}[args.command](args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
