#!/usr/bin/env python3
"""Check the Wave 18 `VERIFIED` tags of `crates/nord-sharc` against the v1.66 SHARC images.

Every checked value is read from the Rust source. This tool holds only where to look (routine pcs,
descriptor addresses, the register each value goes to), no firmware words.

| Rust source | Checked against |
|---|---|
| `fx_run.rs`: `FX1`, `FX2`, `PING_VALUE`, the counters | the instruction at its own pc |
| `sport.rs`: `GLOBAL.start`, `CORE_BASE`, window | the start flags of the FX cores |
| same: window | `xmod` of the six FX 2D receive descriptors |
| `audio_bus_node.rs`: receive base, block width | the FX SPORT3B receive ring |
| `iir_accel.rs`: TCB length, word positions, section counts | the SMP ring |

Images: `--lle-dir`, else `NS4_LLE_DIR`, else built in memory from
`target/fw_unpacked/bank0_CODE.bin`. Without any of these the tool prints `SKIPPED` and exits 0,
or exits 1 under `NS4_REQUIRE_IMAGES=1`. Nothing of the images is printed or written (D20, D128).

    python tools/verify_sharc_w18_provenance.py [--lle-dir DIR]
"""

from __future__ import annotations

import argparse
import os
import re
import struct
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
if str(TOOLS) not in sys.path:  # `python -I` leaves the script's directory out
    sys.path.insert(0, str(TOOLS))

import ns4_dsp_images  # noqa: E402
import ns4_dsp_ldr  # noqa: E402
import ns4_dsp_raw  # noqa: E402
import sharc_visa  # noqa: E402

CODE_BIN = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"

IIR_ACCEL_RS = Path("crates/nord-sharc/src/core/periph/iir_accel.rs")
FX_RUN_RS = Path("crates/nord-sharc/src/runner/fx_run.rs")
SPORT_RS = Path("crates/nord-sharc/src/core/periph/sport.rs")
AUDIO_BUS_NODE_RS = Path("crates/nord-sharc/src/runner/audio_bus_node.rs")

FX1_SRAM, FX2_SRAM = "FX/core1_sram.bin", "FX/core2_sram.bin"
FX1_L2, SMP_SRAM = "FX/core1_l2.bin", "SMP/core1_sram.bin"
IMAGES = (FX1_SRAM, FX2_SRAM, FX1_L2, SMP_SRAM)

# Byte offset `2 * pc` of a flat image holds the instruction at short word address `pc`.
# `(pc, template)`: the instruction there is the template filled with the Rust value.
FX_SITES: dict[str, dict] = {
    "FX1": {
        "image": FX1_SRAM,
        "trigger": [(0x12128C, "R0 = DM({})")],
        "idle_pc": [(0x121290, "IF EQ JUMP {}")],
        "ping_select": [(0x1212E5, "R0 = DM({})")],
        "PING_VALUE": [(0x1212E8, "R1 = {}")],
        "input_base": [(0x1212D9, "R4 = {}")],
        "out": ("Fixed", [(0x121319, "I2 = {}")]),
    },
    "FX2": {
        "image": FX2_SRAM,
        "trigger": [(0x12125C, "R0 = DM({})")],
        "idle_pc": [(0x121260, "IF EQ JUMP {}")],
        "ping_select": [(0x1212B2, "R0 = DM({})")],
        "PING_VALUE": [(0x1212B5, "R1 = {}")],
        "input_base": [(0x1212A0, "R2 = {}")],
        "out": ("Pointer", [(0x1212C5, "DM({}) = R6")]),
        "PEER_COUNTER": [(0x1212EA, "R0 = DM({})")],
        "SELF_COUNTER": [(0x1212E6, "R1 = DM({})"), (0x1212F3, "DM({}) = R0")],
    },
}
# Start handshake: each core sets this data word of its own and polls the other core's through the
# global view. `(image of the setter, pc of the set, image of the poller, pc of the poll, core)`.
FLAG_CELL = 0xC02C0
HANDSHAKE = (
    (FX1_SRAM, 0x121249, FX2_SRAM, 0x12121B, 0),
    (FX2_SRAM, 0x121218, FX1_SRAM, 0x121237, 1),
)

L2_BASE = 0x20000000
RING_VA, RING_COUNT, RING_BYTES = 0x20004260, 8, 20
RX_2D_VAS = (0x200040C8, 0x200040E4, 0x20004100, 0x2000411C, 0x20004138, 0x20004154)
SMP_TCB0_DM, SMP_TCB_COUNT = 0xB2313, 8
DMA_WNR, DMA_TWOD = 1 << 1, 1 << 26

Results = list[tuple[str, bool, str]]
NUM = r"(0x[0-9a-fA-F_]+|\d[\d_]*)"


def find(source: str, pattern: str, what: str) -> re.Match[str]:
    m = re.search(pattern, source, re.DOTALL)
    if not m:
        raise ValueError(f"not found in the Rust source: {what}")
    return m


def num(text: str) -> int:
    return int(text.replace("_", ""), 0)


def const(source: str, name: str) -> int:
    return num(find(source, rf"\bconst {name}: u32 = {NUM};", name)[1])


def instruction(image: bytes, pc: int) -> str:
    """Disassembly text of the instruction at short word address `pc`."""
    insns, _ = sharc_visa.tile(sharc_visa.parcels_le(image[2 * pc : 2 * pc + 6]))
    return sharc_visa.decode(insns[0][1]) if insns else ""


def check_sites(images: dict, image: str, sites: list, value: int) -> tuple[bool, str]:
    bad = [
        f"0x{pc:x}" for pc, t in sites if instruction(images[image], pc) != t.format(f"0x{value:x}")
    ]
    at = ", ".join(f"0x{pc:x}" for pc, _ in sites)
    return not bad, f"0x{value:x} at pc {', '.join(bad) + ' differs' if bad else at}"


def verify_fx_run(repo: Path, images: dict) -> Results:
    src = (repo / FX_RUN_RS).read_text(encoding="utf-8")
    shared = {n: const(src, n) for n in ("PING_VALUE", "PEER_COUNTER", "SELF_COUNTER")}
    results: Results = []
    for core, sites in FX_SITES.items():
        body = find(src, rf"const {core}: FxCore = FxCore \{{(.*?)\n\}};", core)[1]
        values = dict(shared)
        for field in ("trigger", "idle_pc", "ping_select", "input_base"):
            values[field] = num(find(body, rf"\b{field}: {NUM},", f"{core}.{field}")[1])
        out = find(body, rf"\bout: OutLoc::(Fixed|Pointer)\({NUM}\)", f"{core}.out")
        values["out"] = num(out[2])
        for field, where in sites.items():
            if field == "image":
                continue
            kind = None
            if field == "out":
                kind, where = where
            ok, detail = check_sites(images, sites["image"], where, values[field])
            if kind and kind != out[1]:
                ok, detail = False, f"OutLoc::{out[1]}, the listing is OutLoc::{kind}"
            results.append((f"fx_run.{core}.{field}", ok, detail))
    return results


def sport_constants(repo: Path) -> tuple[int, int, tuple[int, int], int]:
    """`GLOBAL` start and end, `CORE_BASE` and `WINDOW_WORDS`."""
    src = (repo / SPORT_RS).read_text(encoding="utf-8")
    window = const(src, "WINDOW_WORDS")
    g = find(src, rf"const GLOBAL: Range<u32> = {NUM}\.\.{NUM};", "GLOBAL")
    cb = find(src, rf"const CORE_BASE: \[u32; 2\] = \[{NUM}, {NUM}\];", "CORE_BASE")
    return num(g[1]), num(g[2]), (num(cb[1]), num(cb[2])), window


def descriptor(l2: bytes, va: int, words: int) -> tuple[int, ...]:
    return struct.unpack_from(f"<{words}I", l2, va - L2_BASE)


def verify_sport(repo: Path, images: dict) -> Results:
    start, end, core_base, window = sport_constants(repo)
    results: Results = []
    geometry = core_base[0] * 4 == start and core_base[1] - core_base[0] == window
    results.append(
        ("sport.geometry", geometry, "CORE_BASE against GLOBAL.start and the window words")
    )
    for setter, set_pc, poller, poll_pc, core in HANDSHAKE:
        alias = core_base[core] * 4 + FLAG_CELL * 4
        own = instruction(images[setter], set_pc) == f"DM(0x{FLAG_CELL:x}) = R3"
        polled = instruction(images[poller], poll_pc) == f"R3 = DM(0x{alias:x})"
        results.append(
            (
                f"sport.handshake_core{core + 1}",
                own and polled,
                f"DM(0x{FLAG_CELL:x}) of core {core + 1} polled at 0x{alias:x} (pc 0x{poll_pc:x})",
            )
        )
    bad = []
    for va in RX_2D_VAS:
        _, addr, cfg, x, xmod = descriptor(images[FX1_L2], va, 5)
        rx_2d = cfg & DMA_WNR and cfg & DMA_TWOD
        if not (rx_2d and start <= addr < end and x == 2 and xmod == window * 4):
            bad.append(f"0x{va:x}")
    results.append(
        (
            "sport.fx_2d_rx_step",
            not bad,
            f"{len(RX_2D_VAS)} descriptors step 0x{window * 4:x} bytes"
            if not bad
            else f"descriptors {', '.join(bad)} differ",
        )
    )
    return results


def verify_audio_bus_node(repo: Path, images: dict) -> Results:
    src = (repo / AUDIO_BUS_NODE_RS).read_text(encoding="utf-8")
    base = const(src, "FX1_SMP_RECEIVE_BASE")
    width = num(find(src, rf"let block = \(frame / 2\) as u32 \* {NUM};", "block width")[1])
    start, _, core_base, _ = sport_constants(repo)
    step = (core_base[1] - core_base[0]) * 4
    # block A then block B, each on core 1 and then on core 2
    want = [start + 4 * (base + block * width) + chip for block in (0, 1) for chip in (0, step)]
    bad = []
    for i in range(RING_COUNT):
        nxt, addr, cfg, count, modify = descriptor(images[FX1_L2], RING_VA + i * RING_BYTES, 5)
        linked = nxt == RING_VA + ((i + 1) % RING_COUNT) * RING_BYTES
        if not (linked and cfg & DMA_WNR and count == width and modify == 4):
            bad.append(f"[{i}] shape")
        if i < len(want) and addr != want[i]:
            bad.append(f"[{i}] address")
    return [
        (
            "audio_bus_node.fx1_smp_receive_ring",
            not bad,
            f"{RING_COUNT} blocks of {width} words from DM(0x{base:x})"
            if not bad
            else ", ".join(bad),
        )
    ]


def verify_iir_accel(repo: Path, images: dict) -> Results:
    src = (repo / IIR_ACCEL_RS).read_text(encoding="utf-8")
    words = const(src, "TCB_WORDS")
    section = const(src, "SECTION_WORDS")
    biquads = const(src, "MAX_BIQUADS")
    next_at = int(find(src, r"fn next\(&self\) -> u32 \{\s*self\.w\[(\d+)\]", "Tcb::next")[1])
    index_at = int(
        find(src, r"fn coef_index\(&self\) -> u32 \{\s*addr\(self\.w\[(\d+)\]", "coef_index")[1]
    )
    ctl = find(
        src,
        r"fn biquads\(&self\) -> u32 \{\s*\(self\.w\[(\d+)\] & (0x[0-9A-Fa-f]+)\) \+ 1",
        "Tcb::biquads",
    )
    ctl_at, mask = int(ctl[1]), num(ctl[2])
    smp = images[SMP_SRAM]
    bad: list[str] = []
    first_index = 0
    if max(next_at, index_at, ctl_at) >= words:
        bad.append(f"a word position is outside the {words} word TCB")
    else:
        for ch in range(SMP_TCB_COUNT):
            tcb = struct.unpack_from(f"<{words}I", smp, 4 * (SMP_TCB0_DM + ch * words))
            top = SMP_TCB0_DM + ((ch + 1) % SMP_TCB_COUNT) * words + words - 1
            first_index = first_index or tcb[index_at]
            if tcb[next_at] != top:
                bad.append(f"ch {ch} next")
            if tcb[index_at] != first_index + ch * biquads * section:
                bad.append(f"ch {ch} coefficient index")
            if (tcb[ctl_at] & mask) + 1 != biquads:
                bad.append(f"ch {ch} biquads")
    return [
        (
            "iir_accel.smp_tcb_ring",
            not bad,
            f"{SMP_TCB_COUNT} TCBs of {words} words, {biquads} x {section} words per channel"
            if not bad
            else ", ".join(bad),
        )
    ]


def run_all(repo: Path, images: dict) -> Results:
    checks = (verify_fx_run, verify_sport, verify_audio_bus_node, verify_iir_accel)
    return [r for check in checks for r in check(repo, images)]


def read_dir(lle_dir: Path) -> dict[str, bytes]:
    return {name: (lle_dir / name).read_bytes() for name in IMAGES}


def build_images(code: bytes) -> dict[str, bytes]:
    """The images of `IMAGES`, in memory, from `bank0_CODE.bin`."""
    chain = ns4_dsp_images.find_chain(code)
    if len(chain) != len(ns4_dsp_images.NAMES):
        raise ValueError(f"{len(chain)} DSP images in bank0_CODE, expected 5")
    fx, _, _, _, smp = (code[o : o + n] for o, n in chain)
    cores = ns4_dsp_ldr.split_cores(ns4_dsp_ldr.parse_blocks(fx)[0])
    return {
        FX1_SRAM: bytes(ns4_dsp_ldr.sram_image(fx, cores[0])),
        FX2_SRAM: bytes(ns4_dsp_ldr.sram_image(fx, cores[1])),
        FX1_L2: bytes(ns4_dsp_ldr.l2_image(fx, cores[0])),
        SMP_SRAM: ns4_dsp_raw.sram_image(smp),
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--repo-root", type=Path, default=ROOT, help="repository with crates/")
    ap.add_argument("--lle-dir", type=Path, help="unpacked images, the NS4_LLE_DIR layout")
    args = ap.parse_args(argv)
    env = os.environ.get("NS4_LLE_DIR")
    lle_dir = args.lle_dir or (Path(env) if env else None)
    if lle_dir is not None:
        missing = [n for n in IMAGES if not (lle_dir / n).is_file()]
        if missing:
            print(f"FAIL: {lle_dir} lacks {', '.join(missing)}", file=sys.stderr)
            return 1
        images = read_dir(lle_dir)
    elif CODE_BIN.is_file():
        images = build_images(CODE_BIN.read_bytes())
    else:
        print("SKIPPED: no NS4_LLE_DIR and no target/fw_unpacked/bank0_CODE.bin")
        return 1 if os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1" else 0

    results = run_all(args.repo_root, images)
    for name, ok, detail in results:
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
    passed = sum(ok for _, ok, _ in results)
    print(f"Summary: {passed}/{len(results)} passed")
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
