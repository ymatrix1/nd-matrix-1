#!/usr/bin/env python3
"""Verify organ output level bus words against local LLE v1.66 boot log and SRAMs.

Checks the PNO core 1 gain-block and swell words referenced by
``crates/nord-core/src/organ/output_level.rs`` and the FX core 1 master gain word
referenced by ``crates/nord-core/src/fx/fw_delay_bus.rs`` against:

- ``boot_log.jsonl`` (ARM boot + settle write stream)
- ``PNO/core1_sram.bin`` (unpacked DSP image SRAM defaults before boot writes)
- ``FX/core1_sram.bin`` (FX core 1 master gain word ``DM(0xB651A)``)
- ``docs/research/data/organ_gain_words_by_program.json`` (per-program load capture)

Only derived numbers (addresses, phase, expected/observed hex and float32) are
written to ``docs/research/data/organ-bus-words.csv``; no firmware blobs are stored.

To build ``.reference/lle166``: build the FX/PNO/ORG SRAM images with
``tools/ns4_dsp_ldr.py --sram`` and capture ``boot_log.jsonl`` with
``tools/arm_bulk_tables.py capture``.

Usage:
    uv run python tools/check_organ_bus_words.py [--lle-dir PATH] [--write-csv]
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CSV = ROOT / "docs" / "research" / "data" / "organ-bus-words.csv"
DEFAULT_PROGRAM_JSON = ROOT / "docs" / "research" / "data" / "organ_gain_words_by_program.json"
DEFAULT_LLE_DIR = ROOT / ".reference" / "lle166"

CSV_FIELDS = [
    "symbol",
    "source",
    "chip",
    "core",
    "dm_addr",
    "phase",
    "expected_hex",
    "observed_hex",
    "observed_f32",
    "match",
    "note",
]

# Expected IEEE-754 bit patterns (VERIFIED formulas / literals in output_level.rs).
MUTE_SENTINEL = 0xBD4CCCCD  # -0.05
GAIN_1_0 = 0x3F800000  # 1.0
ORGAN_SECOND_GAIN_WORD = 0x3FA66666  # 1.3
ORGAN_CHAIN_GAIN_WORD = 0x3FCCCCCD  # 1.6
SWELL_DEFAULT_100 = 0x3F1EB100  # 520 * 100^2 / 2^23
FX_MASTER_GAIN_WORD = 0x3E3F1412  # 0.1866

# Mute sentinel * gain (float32). Note: boot_log writes 0xBDA3D70B for -0.05 * 1.6
# (1 ULP above IEEE-754 f32(-0.05) * f32(1.6) = 0xBDA3D70A).
MUTED_SECOND_GAIN = 0xBD851EB8  # -0.05 * 1.3 (bit-exact in f32)
MUTED_CHAIN_GAIN = 0xBDA3D70B  # -0.05 * 1.6 (observed in boot_log, 1 ULP vs 0xBDA3D70A)

BOOT_TARGETS: list[tuple[str, str, int, int, str, int, str]] = [
    # (symbol, chip, core, dm_addr, phase, expected_word, note)
    (
        "ORGAN_SECOND_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2FF0,
        "boot",
        MUTED_SECOND_GAIN,
        "mute sentinel (-0.05) * 1.3, bit-exact",
    ),
    (
        "ORGAN_SECOND_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2FF1,
        "boot",
        MUTED_SECOND_GAIN,
        "mute sentinel (-0.05) * 1.3, bit-exact",
    ),
    (
        "ORGAN_SECOND_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2FFF,
        "boot",
        MUTED_SECOND_GAIN,
        "mute sentinel (-0.05) * 1.3, bit-exact",
    ),
    (
        "ORGAN_SECOND_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB3000,
        "boot",
        MUTED_SECOND_GAIN,
        "mute sentinel (-0.05) * 1.3, bit-exact",
    ),
    (
        "ORGAN_SECOND_GAIN_WORD",
        "PNO",
        1,
        0xB2FFF,
        "settle 3",
        ORGAN_SECOND_GAIN_WORD,
        "slot +0x0F active gain 1.3, bit-exact",
    ),
    (
        "ORGAN_SECOND_GAIN_WORD",
        "PNO",
        1,
        0xB3000,
        "settle 3",
        ORGAN_SECOND_GAIN_WORD,
        "slot +0x0F active gain 1.3, bit-exact",
    ),
    (
        "ORGAN_CHAIN_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2ECF,
        "boot",
        MUTED_CHAIN_GAIN,
        "mute sentinel * 1.6 (1 ULP above f32(-0.05)*f32(1.6)=0xBDA3D70A)",
    ),
    (
        "ORGAN_CHAIN_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2ED0,
        "boot",
        MUTED_CHAIN_GAIN,
        "mute sentinel * 1.6 (1 ULP above f32(-0.05)*f32(1.6)=0xBDA3D70A)",
    ),
    (
        "ORGAN_CHAIN_GAIN_WORD_MUTED",
        "PNO",
        1,
        0xB2EDE,
        "boot",
        MUTED_CHAIN_GAIN,
        "mute sentinel * 1.6 (1 ULP above f32(-0.05)*f32(1.6)=0xBDA3D70A)",
    ),
    (
        "ORGAN_SLOT_UNITY",
        "PNO",
        1,
        0xB301D,
        "settle 3",
        GAIN_1_0,
        "slot gain 1.0 in settle 3, bit-exact",
    ),
    (
        "ORGAN_SLOT_UNITY",
        "PNO",
        1,
        0xB301E,
        "settle 3",
        GAIN_1_0,
        "slot gain 1.0 in settle 3, bit-exact",
    ),
    (
        "SWELL_DEFAULT",
        "PNO",
        1,
        0xB44CD,
        "boot",
        SWELL_DEFAULT_100,
        "swell_word(100) = 520*100^2/2^23, bit-exact",
    ),
]

SRAM_TARGETS: list[tuple[str, str, str, int, int, str]] = [
    # (symbol, rel_path, chip, dm_addr, expected_word, note)
    (
        "FX_MASTER_GAIN_WORD",
        "FX/core1_sram.bin",
        "FX",
        0xB651A,
        FX_MASTER_GAIN_WORD,
        "FX core 1 master gain 0.1866, bit-exact",
    ),
    (
        "PNO_SRAM_DEFAULT_B2FF0",
        "PNO/core1_sram.bin",
        "PNO",
        0xB2FF0,
        GAIN_1_0,
        "image default 1.0 before boot stream",
    ),
    (
        "PNO_SRAM_DEFAULT_B2FFF",
        "PNO/core1_sram.bin",
        "PNO",
        0xB2FFF,
        GAIN_1_0,
        "image default 1.0 before boot stream",
    ),
    (
        "PNO_SRAM_DEFAULT_B44CD",
        "PNO/core1_sram.bin",
        "PNO",
        0xB44CD,
        0x00000000,
        "image default 0.0 before boot stream",
    ),
]


def u32_to_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word & 0xFFFFFFFF))[0]


def read_sram_word(path: Path, dm_addr: int) -> int:
    with path.open("rb") as f:
        f.seek(dm_addr * 4)
        data = f.read(4)
    if len(data) != 4:
        raise ValueError(f"{path}: DM 0x{dm_addr:X} out of range")
    return struct.unpack("<I", data)[0]


def scan_boot_log(
    path: Path, wanted: set[tuple[str, int, int, str]]
) -> dict[tuple[str, int, int, str], int]:
    """Return last written u32 word for each (chip, core, dm_addr, phase) key."""
    found: dict[tuple[str, int, int, str], int] = {}
    with path.open("r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            rec = json.loads(line)
            dm_str = rec.get("dm")
            if not dm_str:
                continue
            key = (
                str(rec.get("chip", "")),
                int(rec.get("core", -1)),
                int(dm_str, 16),
                str(rec.get("phase", "")),
            )
            if key in wanted:
                found[key] = int(rec["w2"], 16)
    return found


def collect_rows(lle_dir: Path, program_json: Path | None = None) -> list[dict[str, str]]:
    boot_log = lle_dir / "boot_log.jsonl"
    wanted = {(chip, core, dm, phase) for _, chip, core, dm, phase, _, _ in BOOT_TARGETS}
    boot_words = scan_boot_log(boot_log, wanted)

    rows: list[dict[str, str]] = []
    for symbol, chip, core, dm, phase, expected, note in BOOT_TARGETS:
        key = (chip, core, dm, phase)
        if key not in boot_words:
            rows.append(
                {
                    "symbol": symbol,
                    "source": "boot_log.jsonl",
                    "chip": chip,
                    "core": str(core),
                    "dm_addr": f"0x{dm:05X}",
                    "phase": phase,
                    "expected_hex": f"0x{expected:08X}",
                    "observed_hex": "MISSING",
                    "observed_f32": "",
                    "match": "false",
                    "note": note,
                }
            )
            continue
        obs = boot_words[key]
        rows.append(
            {
                "symbol": symbol,
                "source": "boot_log.jsonl",
                "chip": chip,
                "core": str(core),
                "dm_addr": f"0x{dm:05X}",
                "phase": phase,
                "expected_hex": f"0x{expected:08X}",
                "observed_hex": f"0x{obs:08X}",
                "observed_f32": f"{u32_to_f32(obs):.7g}",
                "match": "true" if obs == expected else "false",
                "note": note,
            }
        )

    for symbol, rel_path, chip, dm, expected, note in SRAM_TARGETS:
        obs = read_sram_word(lle_dir / rel_path, dm)
        rows.append(
            {
                "symbol": symbol,
                "source": rel_path,
                "chip": chip,
                "core": "1",
                "dm_addr": f"0x{dm:05X}",
                "phase": "image",
                "expected_hex": f"0x{expected:08X}",
                "observed_hex": f"0x{obs:08X}",
                "observed_f32": f"{u32_to_f32(obs):.7g}",
                "match": "true" if obs == expected else "false",
                "note": note,
            }
        )

    if program_json and program_json.is_file():
        data = json.loads(program_json.read_text(encoding="utf-8"))
        for prog_name, words in sorted(data.get("programs", {}).items()):
            for addr_str in ("0xb2ff0", "0xb2fff"):
                if addr_str not in words:
                    continue
                obs = int(words[addr_str], 16)
                dm = int(addr_str, 16)
                rows.append(
                    {
                        "symbol": "ORGAN_SECOND_GAIN_WORD",
                        "source": "organ_gain_words_by_program.json",
                        "chip": "PNO",
                        "core": "1",
                        "dm_addr": f"0x{dm:05X}",
                        "phase": "load",
                        "expected_hex": f"0x{ORGAN_SECOND_GAIN_WORD:08X}",
                        "observed_hex": f"0x{obs:08X}",
                        "observed_f32": f"{u32_to_f32(obs):.7g}",
                        "match": "true" if obs == ORGAN_SECOND_GAIN_WORD else "false",
                        "note": prog_name,
                    }
                )

    return rows


def write_csv(rows: list[dict[str, str]], path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=CSV_FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def read_csv(path: Path) -> list[dict[str, str]]:
    with path.open("r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--lle-dir",
        type=Path,
        default=Path(os.environ.get("NS4_LLE166_DIR", str(DEFAULT_LLE_DIR))),
        help="Path to local lle166 directory containing boot_log.jsonl and SRAM dumps.",
    )
    parser.add_argument("--program-json", type=Path, default=DEFAULT_PROGRAM_JSON)
    parser.add_argument("--csv", type=Path, default=DEFAULT_CSV)
    parser.add_argument("--write-csv", action="store_true", help="Write verified rows to --csv.")
    args = parser.parse_args(argv)

    if not args.lle_dir.is_dir():
        print(f"SKIP: local LLE directory not found: {args.lle_dir}", file=sys.stderr)
        return 0

    rows = collect_rows(args.lle_dir, args.program_json)
    mismatches = [r for r in rows if r["match"] != "true"]

    if args.write_csv:
        write_csv(rows, args.csv)
        print(f"Wrote {len(rows)} rows to {args.csv}")
    else:
        print(f"Checked {len(rows)} rows against {args.lle_dir}")

    if mismatches:
        for r in mismatches:
            print(
                f"MISMATCH {r['symbol']} {r['chip']}{r['core']} {r['dm_addr']} "
                f"({r['phase']}): expected {r['expected_hex']}, got {r['observed_hex']}",
                file=sys.stderr,
            )
        return 1

    print(f"OK: all {len(rows)} organ/FX bus word checks matched.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
