#!/usr/bin/env python3
"""Verify Wave 15 Organ & Piano provenance claims against OS v1.66 `bank0_CODE.bin`.

Parses constants directly from Rust source files (never hardcoding copies without cross-checking)
and verifies them against the unpacked OS v1.66 ARM image (`target/fw_unpacked/bank0_CODE.bin`)
and optional FX core 1 SRAM dump (`.reference/lle166/FX/core1_sram.bin`):

1. `organ/drawbar.rs` `FIRMWARE_DRAWBAR_CURVE` matches the 9-entry `u32` table at
   `bank0_CODE@0xC02B0EC0`, and all PC-relative `ldr` literal-pool references to that table in
   `bank0_CODE.bin` come from B3/Bass (`0xC00BDC94`, `0xC00BE3AC`) and Pipe1/Pipe2 (`0xC022AFE8`).
2. `organ/scanner.rs` Pipe vibrato bank programming routine `0xC022D9F0` is called via `bl` from
   the 6 expected organ apply / reset sites (`0xC01209C4`, `0xC0120C60`, `0xC0237080`,
   `0xC0237090`, `0xC02371C8`, `0xC02371D8`).
3. `organ/rotor_arm.rs` `TICK_HZ = 24_000.0` matches the 24 MHz literal (`0x016E3600`) used in
   timer setup (`0xC0050328`).
4. `engine/volume_smooth.rs` `POLE = 0x3F7E_B851` is present in `FX/core1_sram.bin` when supplied.

No firmware bytes or disassembly text are stored in this file (D20/D128).
When firmware images are absent, `--skip-missing` (or pytest skip) exits cleanly with status 0.

    uv run python tools/verify_lle_organ_piano_wave15.py \\
        target/fw_unpacked/bank0_CODE.bin \\
        --fx-sram .reference/lle166/FX/core1_sram.bin
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ARM_BASE = 0xC0000000
DRAWBAR_TABLE_ADDR = 0xC02B0EC0
PIPE_VIBRATO_FN = 0xC022D9F0
TIMER_CLOCK_LITERAL = 24_000_000
EXPECTED_DRAWBAR_LDRS = (0xC00BDC94, 0xC00BE3AC, 0xC022AFE8)
EXPECTED_PIPE_VIB_CALLERS = (
    0xC01209C4,
    0xC0120C60,
    0xC0237080,
    0xC0237090,
    0xC02371C8,
    0xC02371D8,
)
EXPECTED_TIMER_LIT_REFS = (0xC0050328, 0xC00698A8, 0xC029EB1C)

DEFAULT_REPO = Path(__file__).resolve().parent.parent
DEFAULT_DRAWBAR_RS = DEFAULT_REPO / "crates/nord-core/src/organ/drawbar.rs"
DEFAULT_ROTOR_ARM_RS = DEFAULT_REPO / "crates/nord-core/src/organ/rotor_arm.rs"
DEFAULT_NPNO_LEVEL_RS = DEFAULT_REPO / "crates/nord-core/src/piano/npno_level.rs"
DEFAULT_VOL_SMOOTH_RS = DEFAULT_REPO / "crates/nord-core/src/engine/volume_smooth.rs"


@dataclass(frozen=True)
class Wave15Report:
    """Summary of all Wave 15 static image checks."""

    drawbar_curve: tuple[int, ...]
    drawbar_table_ok: bool
    drawbar_ldr_sites: tuple[int, ...]
    pipe_vibrato_callers: tuple[int, ...]
    timer_clock_refs: tuple[int, ...]
    release_codes_field: int
    volume_pole_word: int
    fx_pole_hits: int | None

    @property
    def ok(self) -> bool:
        return (
            self.drawbar_table_ok
            and self.drawbar_ldr_sites == EXPECTED_DRAWBAR_LDRS
            and self.pipe_vibrato_callers == EXPECTED_PIPE_VIB_CALLERS
            and all(ref in self.timer_clock_refs for ref in EXPECTED_TIMER_LIT_REFS)
            and self.release_codes_field == 0x72
            and (self.fx_pole_hits is None or self.fx_pole_hits > 0)
        )


def parse_drawbar_curve(src: str) -> tuple[int, ...]:
    """Parse `pub const FIRMWARE_DRAWBAR_CURVE: [u8; 9] = [...]` from `drawbar.rs`."""
    m = re.search(r"pub const FIRMWARE_DRAWBAR_CURVE:\s*\[u8;\s*9\]\s*=\s*\[([^\]]+)\];", src)
    if not m:
        raise ValueError("FIRMWARE_DRAWBAR_CURVE not found in drawbar.rs")
    values = tuple(
        int(tok.strip().replace("_", ""), 0) for tok in m.group(1).split(",") if tok.strip()
    )
    if len(values) != 9:
        raise ValueError(f"Expected 9 drawbar entries, got {len(values)}")
    return values


def parse_release_codes_field(src: str) -> int:
    """Parse `const RELEASE_CODES_FIELD: usize = 0x72;` from `npno_level.rs`."""
    m = re.search(r"const RELEASE_CODES_FIELD:\s*usize\s*=\s*(0x[0-9A-Fa-f_]+|\d+);", src)
    if not m:
        raise ValueError("RELEASE_CODES_FIELD not found in npno_level.rs")
    return int(m.group(1).replace("_", ""), 0)


def parse_volume_pole_word(src: str) -> int:
    """Parse `const POLE: f32 = f32::from_bits(0x3F7E_B851);` from `volume_smooth.rs`."""
    m = re.search(r"const POLE:\s*f32\s*=\s*f32::from_bits\((0x[0-9A-Fa-f_]+)\);", src)
    if not m:
        raise ValueError("POLE constant not found in volume_smooth.rs")
    return int(m.group(1).replace("_", ""), 16)


def parse_tick_hz(src: str) -> float:
    """Parse `pub const TICK_HZ: f64 = 24_000.0;` from `rotor_arm.rs`."""
    m = re.search(r"pub const TICK_HZ:\s*f64\s*=\s*([0-9_]+(?:\.[0-9_]+)?);", src)
    if not m:
        raise ValueError("TICK_HZ not found in rotor_arm.rs")
    return float(m.group(1).replace("_", ""))


def find_literal_pools(code: bytes, value: int) -> list[int]:
    """Return ARM addresses containing `value` as a little-endian `u32`."""
    pat = struct.pack("<I", value)
    hits: list[int] = []
    pos = 0
    while True:
        idx = code.find(pat, pos)
        if idx < 0:
            break
        if idx % 4 == 0:
            hits.append(ARM_BASE + idx)
        pos = idx + 1
    return hits


def find_pc_rel_ldr_sites(code: bytes, pool_addrs: set[int]) -> list[int]:
    """Return ARM addresses of `ldr rD, [pc, #+/-imm]` referencing any address in `pool_addrs`."""
    sites: list[int] = []
    for off in range(0, len(code) - 3, 4):
        w = struct.unpack_from("<I", code, off)[0]
        if (w & 0x0F7F0000) != 0x051F0000:
            continue
        imm = w & 0xFFF
        if not (w & 0x00800000):
            imm = -imm
        target = ARM_BASE + off + 8 + imm
        if target in pool_addrs:
            sites.append(ARM_BASE + off)
    return sorted(sites)


def find_bl_callers(code: bytes, target_addr: int) -> list[int]:
    """Return ARM addresses of unconditional `bl target_addr` instructions."""
    callers: list[int] = []
    for off in range(0, len(code) - 3, 4):
        w = struct.unpack_from("<I", code, off)[0]
        if (w & 0xFF000000) != 0xEB000000:
            continue
        imm = w & 0x00FFFFFF
        if imm & 0x00800000:
            imm -= 0x01000000
        dest = (ARM_BASE + off + 8 + (imm << 2)) & 0xFFFFFFFF
        if dest == target_addr:
            callers.append(ARM_BASE + off)
    return callers


def verify_images(
    code: bytes,
    *,
    drawbar_rs: str,
    rotor_arm_rs: str,
    npno_level_rs: str,
    volume_smooth_rs: str,
    fx_sram: bytes | None = None,
) -> Wave15Report:
    """Run all Wave 15 checks against in-memory image bytes and Rust sources."""
    curve = parse_drawbar_curve(drawbar_rs)
    release_field = parse_release_codes_field(npno_level_rs)
    pole_word = parse_volume_pole_word(volume_smooth_rs)
    tick_hz = parse_tick_hz(rotor_arm_rs)
    if tick_hz != 24_000.0:
        raise ValueError(f"Expected TICK_HZ == 24000.0, got {tick_hz}")

    table_off = DRAWBAR_TABLE_ADDR - ARM_BASE
    if table_off + 36 > len(code):
        raise ValueError("Drawbar table offset extends past bank0_CODE.bin")
    fw_curve = struct.unpack_from("<9I", code, table_off)
    pool_addrs = set(find_literal_pools(code, DRAWBAR_TABLE_ADDR))
    ldr_sites = tuple(find_pc_rel_ldr_sites(code, pool_addrs))
    pipe_callers = tuple(find_bl_callers(code, PIPE_VIBRATO_FN))
    timer_refs = tuple(find_literal_pools(code, TIMER_CLOCK_LITERAL))

    fx_hits: int | None = None
    if fx_sram is not None:
        pat = struct.pack("<I", pole_word)
        fx_hits = 0
        pos = 0
        while True:
            idx = fx_sram.find(pat, pos)
            if idx < 0:
                break
            fx_hits += 1
            pos = idx + 4

    return Wave15Report(
        drawbar_curve=curve,
        drawbar_table_ok=(fw_curve == curve),
        drawbar_ldr_sites=ldr_sites,
        pipe_vibrato_callers=pipe_callers,
        timer_clock_refs=timer_refs,
        release_codes_field=release_field,
        volume_pole_word=pole_word,
        fx_pole_hits=fx_hits,
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("code", type=Path, help="Path to unpacked bank0_CODE.bin (OS v1.66)")
    ap.add_argument("--fx-sram", type=Path, default=None, help="Optional FX core1_sram.bin")
    ap.add_argument(
        "--skip-missing",
        action="store_true",
        help="Exit 0 with SKIP message if image file is absent",
    )
    ns = ap.parse_args(argv)

    if not ns.code.is_file():
        if ns.skip_missing:
            print(f"SKIP: firmware image not found: {ns.code}")
            return 0
        print(f"ERROR: firmware image not found: {ns.code}", file=sys.stderr)
        return 2

    code = ns.code.read_bytes()
    fx_sram = ns.fx_sram.read_bytes() if (ns.fx_sram and ns.fx_sram.is_file()) else None

    report = verify_images(
        code,
        drawbar_rs=DEFAULT_DRAWBAR_RS.read_text(encoding="utf-8"),
        rotor_arm_rs=DEFAULT_ROTOR_ARM_RS.read_text(encoding="utf-8"),
        npno_level_rs=DEFAULT_NPNO_LEVEL_RS.read_text(encoding="utf-8"),
        volume_smooth_rs=DEFAULT_VOL_SMOOTH_RS.read_text(encoding="utf-8"),
        fx_sram=fx_sram,
    )

    print(
        f"drawbar_table_ok={report.drawbar_table_ok} "
        f"ldr_sites={[hex(a) for a in report.drawbar_ldr_sites]}"
    )
    print(f"pipe_vibrato_callers={[hex(a) for a in report.pipe_vibrato_callers]}")
    print(f"timer_clock_refs={[hex(a) for a in report.timer_clock_refs]}")
    print(
        f"release_codes_field={report.release_codes_field:#x} "
        f"volume_pole_word={report.volume_pole_word:#010x} "
        f"fx_pole_hits={report.fx_pole_hits}"
    )
    return 0 if report.ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
