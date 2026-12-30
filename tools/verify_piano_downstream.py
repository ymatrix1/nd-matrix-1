#!/usr/bin/env python3
"""Verify `crates/nord-core/src/piano/downstream.rs` constants against local v1.66 artifacts.

Checks (zero firmware bytes or disassembly committed; D20, D128):
  - SMP image inside `bank0_CODE.bin` (chain index 4, raw block stream):
      - signed 16-bit immediate `-29` (`0xFFE3`) at short-word PC `0x1C0921`
      - unity post-stage gain `DM(0x94098) == 0x3F800000` (`1.0`)
      - gate words `DM(0x9403E..0x94048)` are `0.0` in the image
  - FX Core1 SRAM (`core1_sram.bin` or `--fx-sram`):
      - `DM(0xB651A) == 0x3E3F1412` (`FX_MASTER_GAIN_WORD`, `0.1866`)
      - `DM(0xB6519) == 0x3F800000` (`1.0`)
      - `DM(0xB6518) == 0x00000000` (`0.0`, muted in the image)
      - immediate load at `0x121321` equals `0x3F7FBE77` (`FX_DAC_CLIP_WORD`, `0.999`)
  - LLE `boot_log.jsonl` (optional `--boot-log`):
      - `0` writes to `FX DM(0xB6518)` (boot harness fires no master volume event)
      - `FX DM(0xC2893, 0xC2894, 0xC28A2, 0xC28A3)` written `-0.05` (`0xBD4CCCCD`) at boot
        and `1.0` (`0x3F800000`) at settle 3
      - `SMP DM(0x9403E, 0x94042, 0x94046)` written `1.0` at boot and `0.0` at settle 5

Usage:
    uv run python tools/verify_piano_downstream.py \
        --code target/fw_unpacked/bank0_CODE.bin \
        --fx-sram .reference/lle166/FX/core1_sram.bin \
        --boot-log .reference/lle166/boot_log.jsonl
"""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_dsp_images
import ns4_dsp_raw

ROOT = Path(__file__).resolve().parents[1]
DOWNSTREAM_RS = ROOT / "crates" / "nord-core" / "src" / "piano" / "downstream.rs"

SMP_CHAIN_INDEX = 4
SMP_POST_SHIFT_PC = 0x1C0921
SMP_POST_SHIFT_WANT = -29  # 0xFFE3 as signed 16-bit immediate
SMP_POST_GAIN_DM = 0x94098
SMP_POST_GATE_DMS = (0x9403E, 0x94040, 0x94042, 0x94044, 0x94046, 0x94048)

FX_MASTER_LEVEL_DM = 0xB6518
FX_MASTER_AUX_DM = 0xB6519
FX_MASTER_GAIN_DM = 0xB651A
FX_DAC_CLIP_PC = 0x121321

LAYER_A_PIANO_DMS = ("0xc2893", "0xc2894", "0xc28a2", "0xc28a3")
SMP_GATE_WRITE_DMS = ("0x9403e", "0x94042", "0x94046")
SENTINEL_NEG_0_05 = "0xbd4ccccd"
FLOAT_ONE = "0x3f800000"
FLOAT_ZERO = "0x00000000"


def u32_to_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def dm_word(buf: bytes | bytearray, dm_addr: int) -> int:
    return struct.unpack_from("<I", buf, 4 * dm_addr)[0]


def short_word(buf: bytes | bytearray, pc: int) -> int:
    return struct.unpack_from("<H", buf, 2 * pc)[0]


def parse_rust_constants(src: str) -> dict[str, int | float]:
    """Extract the key downstream constants from `downstream.rs`."""
    out: dict[str, int | float] = {}
    m_ring = re.search(
        r"pub const SMP_RING_PER_BUS_WORD:\s*f32\s*=\s*1\.0\s*/\s*([0-9_]+)\.0;", src
    )
    if m_ring:
        out["SMP_RING_PER_BUS_WORD"] = 1.0 / float(m_ring.group(1).replace("_", ""))
    for name in ("FX_MASTER_GAIN_WORD", "FX_DAC_CLIP_WORD"):
        m = re.search(rf"pub const {name}:\s*u32\s*=\s*(0x[0-9A-Fa-f_]+);", src)
        if m:
            out[name] = int(m.group(1).replace("_", ""), 16)
    return out


def build_smp_sram(code: bytes) -> bytearray:
    """Reconstruct flat SMP SRAM from `bank0_CODE.bin`."""
    off, length = ns4_dsp_images.find_chain(code)[SMP_CHAIN_INDEX]
    smp = code[off : off + length]
    blocks, _ = ns4_dsp_raw.parse_blocks(smp)
    sram = bytearray(ns4_dsp_raw.SRAM_BYTES)
    for blk in blocks:
        payload = smp[
            blk.offset + ns4_dsp_raw.HEADER : blk.offset + ns4_dsp_raw.HEADER + blk.payload
        ]
        if blk.tag == ns4_dsp_raw.DATA:
            sram[4 * blk.address : 4 * blk.address + len(payload)] = payload
        elif blk.tag == ns4_dsp_raw.CODE:
            sram[2 * blk.address : 2 * blk.address + len(payload)] = payload
    return sram


def verify_smp_sram(sram: bytes | bytearray, consts: dict[str, int | float]) -> list[str]:
    """Verify SMP post-stage shift `-29`, unity gain, and default-closed gates."""
    errors: list[str] = []
    raw_imm = short_word(sram, SMP_POST_SHIFT_PC)
    signed_imm = struct.unpack("<h", struct.pack("<H", raw_imm))[0]
    if signed_imm != SMP_POST_SHIFT_WANT:
        errors.append(
            f"SMP PC 0x{SMP_POST_SHIFT_PC:X}: got imm {signed_imm}, want {SMP_POST_SHIFT_WANT}"
        )
    expected_ring = 2.0**signed_imm
    got_ring = consts.get("SMP_RING_PER_BUS_WORD")
    if got_ring != expected_ring:
        errors.append(f"SMP_RING_PER_BUS_WORD: got {got_ring}, want {expected_ring}")
    gain_word = dm_word(sram, SMP_POST_GAIN_DM)
    if gain_word != 0x3F80_0000:
        errors.append(f"SMP DM(0x{SMP_POST_GAIN_DM:X}): got 0x{gain_word:08X}, want 0x3F800000")
    for dm in SMP_POST_GATE_DMS:
        val = dm_word(sram, dm)
        if val != 0:
            errors.append(f"SMP DM(0x{dm:X}): got 0x{val:08X}, want 0x00000000")
    return errors


def verify_fx_sram(sram: bytes | bytearray, consts: dict[str, int | float]) -> list[str]:
    """Verify FX Core1 master stage words and DAC clip immediate."""
    errors: list[str] = []
    want_gain = consts.get("FX_MASTER_GAIN_WORD")
    got_gain = dm_word(sram, FX_MASTER_GAIN_DM)
    if got_gain != want_gain:
        want_s = hex(want_gain) if want_gain is not None else None
        errors.append(f"FX DM(0x{FX_MASTER_GAIN_DM:X}): got 0x{got_gain:08X}, want {want_s}")
    aux = dm_word(sram, FX_MASTER_AUX_DM)
    if aux != 0x3F80_0000:
        errors.append(f"FX DM(0x{FX_MASTER_AUX_DM:X}): got 0x{aux:08X}, want 0x3F800000")
    lvl = dm_word(sram, FX_MASTER_LEVEL_DM)
    if lvl != 0:
        errors.append(f"FX DM(0x{FX_MASTER_LEVEL_DM:X}): got 0x{lvl:08X}, want 0x00000000")
    h1 = short_word(sram, FX_DAC_CLIP_PC + 1)
    h2 = short_word(sram, FX_DAC_CLIP_PC + 2)
    clip = (h1 << 16) | h2
    want_clip = consts.get("FX_DAC_CLIP_WORD")
    if clip != want_clip:
        want_s = hex(want_clip) if want_clip is not None else None
        errors.append(f"FX PC 0x{FX_DAC_CLIP_PC:X} clip imm: got 0x{clip:08X}, want {want_s}")
    return errors


def verify_boot_log(path: Path) -> list[str]:
    """Verify boot/settle write observations from `boot_log.jsonl`."""
    errors: list[str] = []
    master_writes = 0
    fx_layer: dict[tuple[str, str], str] = {}
    smp_gate: dict[tuple[str, str], str] = {}
    with path.open(encoding="utf-8") as f:
        for line in f:
            row = json.loads(line)
            chip = row.get("chip")
            dm = str(row.get("dm", "")).lower()
            phase = str(row.get("phase", ""))
            w2 = str(row.get("w2", "")).lower()
            if chip == "FX" and dm == f"0x{FX_MASTER_LEVEL_DM:x}":
                master_writes += 1
            if chip == "FX" and dm in LAYER_A_PIANO_DMS:
                fx_layer[(phase, dm)] = w2
            if chip == "SMP" and dm in SMP_GATE_WRITE_DMS:
                smp_gate[(phase, dm)] = w2
    if master_writes != 0:
        errors.append(
            f"boot_log FX DM(0x{FX_MASTER_LEVEL_DM:X}): expected 0 writes, got {master_writes}"
        )
    for dm in LAYER_A_PIANO_DMS:
        if fx_layer.get(("boot", dm)) != SENTINEL_NEG_0_05:
            errors.append(
                f"boot_log FX boot {dm}: got {fx_layer.get(('boot', dm))}, want {SENTINEL_NEG_0_05}"
            )
        if fx_layer.get(("settle 3", dm)) != FLOAT_ONE:
            errors.append(
                f"boot_log FX settle 3 {dm}: got {fx_layer.get(('settle 3', dm))}, want {FLOAT_ONE}"
            )
    for dm in SMP_GATE_WRITE_DMS:
        if smp_gate.get(("boot", dm)) != FLOAT_ONE:
            errors.append(
                f"boot_log SMP boot {dm}: got {smp_gate.get(('boot', dm))}, want {FLOAT_ONE}"
            )
        if smp_gate.get(("settle 5", dm)) != FLOAT_ZERO:
            got = smp_gate.get(("settle 5", dm))
            errors.append(f"boot_log SMP settle 5 {dm}: got {got}, want {FLOAT_ZERO}")
    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--code", type=Path, help="Path to bank0_CODE.bin")
    ap.add_argument("--fx-sram", type=Path, help="Path to LLE FX/core1_sram.bin")
    ap.add_argument("--boot-log", type=Path, help="Path to LLE boot_log.jsonl")
    ap.add_argument("--downstream-rs", type=Path, default=DOWNSTREAM_RS)
    args = ap.parse_args(argv)

    consts = parse_rust_constants(args.downstream_rs.read_text(encoding="utf-8"))
    errors: list[str] = []

    if args.code:
        sram = build_smp_sram(args.code.read_bytes())
        errs = verify_smp_sram(sram, consts)
        print(f"SMP post-stage (bank0_CODE.bin): {'OK' if not errs else 'FAIL'}")
        errors.extend(errs)
    if args.fx_sram:
        errs = verify_fx_sram(args.fx_sram.read_bytes(), consts)
        print(f"FX master/DAC (core1_sram.bin): {'OK' if not errs else 'FAIL'}")
        errors.extend(errs)
    if args.boot_log:
        errs = verify_boot_log(args.boot_log)
        print(f"LLE boot_log.jsonl: {'OK' if not errs else 'FAIL'}")
        errors.extend(errs)

    for e in errors:
        print("FAIL:", e, file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
