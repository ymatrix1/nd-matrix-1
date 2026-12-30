#!/usr/bin/env python3
"""Verify FX clean-drive routine copies and delay-bus gain words against local v1.66 LLE files.

Checks only derived facts (IEEE-754 word values, measured errors, byte-identity length, and
boot-log installation counts); never stores raw firmware bytes or disassembly (D20, D128).

The four gain words are read from the Rust constants (`level_chain.rs`,
`organ/output_level.rs`, `piano/downstream.rs`).

Checked items:
- `fx/fw_delay_bus.rs`:
  - `SYNTH_POST_DELAY_WORD` (3.25 = 0x40500000) in FX core 1 `boot_log.jsonl` rows 7..9
  - `PIANO_POST_DELAY_WORD` (2.5 = 0x40200000) in FX core 1 `boot_log.jsonl` rows 5..6
  - `ORGAN_SECOND_GAIN_WORD` (1.3 = 0x3FA66666) via PNO core 1 boot mute sentinel
    (`-0.05 * 1.3 = 0xBD851EB8`) at `DM(0xB2FF0..1)`
  - `FX_MASTER_GAIN_WORD` (0x3E3F1412 = 0.1866) at FX core 1 `DM(0xB651A)` in `core1_sram.bin`
  - Pre-delay reference rows: piano 1.14 (`0x3F91EB85`, rows 0..1) and synth 0.25 (`0x3E800000`,
    rows 2..4)
- `fx/fw_clean_drive_stage.rs`:
  - `0x12500A` (FX core 1), `0x124696` (FX core 2), and `0x125371` (PNO core 1) share an
    identical prefix of 692 bytes in their flat SRAM images
  - `boot_log.jsonl` installs `0x0012500A` on FX core 1 (5 units) and `0x00125371` on PNO core 1
    (1 unit) from `pc=0xC021CED0`

Usage:
    uv run python tools/verify_fx_drive_delay_bus.py [--lle-dir PATH]
"""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

#: Rust constants under check, and the file that declares each.
RUST_CONSTANTS = {
    "SYNTH_POST_DELAY_WORD": "crates/nord-core/src/level_chain.rs",
    "PIANO_POST_DELAY_WORD": "crates/nord-core/src/level_chain.rs",
    "ORGAN_SECOND_GAIN_WORD": "crates/nord-core/src/organ/output_level.rs",
    "FX_MASTER_GAIN_WORD": "crates/nord-core/src/piano/downstream.rs",
}


def parse_const(src: str, name: str) -> str:
    """Return the literal of `const <name>: <type> = <literal>;` in Rust source."""
    m = re.search(rf"const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*([0-9A-Fa-fx_.]+)\s*;", src)
    if not m:
        raise ValueError(f"const {name} not found")
    return m.group(1).replace("_", "")


def f32_to_u32(value: float) -> int:
    return struct.unpack(">I", struct.pack(">f", value))[0]


def f32_from_u32(word: int) -> float:
    return struct.unpack(">f", struct.pack(">I", word & 0xFFFFFFFF))[0]


def rust_words(root: Path = ROOT) -> dict[str, int]:
    """The 32-bit word of every constant in `RUST_CONSTANTS`, read from the Rust source."""
    out: dict[str, int] = {}
    for name, rel in RUST_CONSTANTS.items():
        lit = parse_const((root / rel).read_text(encoding="utf-8"), name)
        out[name] = int(lit, 16) if lit.startswith("0x") else f32_to_u32(float(lit))
    return out


RUST = rust_words()
SYNTH_POST = (RUST["SYNTH_POST_DELAY_WORD"], f32_from_u32(RUST["SYNTH_POST_DELAY_WORD"]))
PIANO_POST = (RUST["PIANO_POST_DELAY_WORD"], f32_from_u32(RUST["PIANO_POST_DELAY_WORD"]))
ORGAN_SECOND = f32_from_u32(RUST["ORGAN_SECOND_GAIN_WORD"])

#: Expected delay-bus gain words in FX core 1 `boot_log.jsonl` (chip, core, dm_addr -> expected).
FX1_BOOT_WORDS: dict[int, tuple[str, int, float]] = {
    0xC2781: ("piano_pre_row0_l", 0x3F91EB85, 1.14),
    0xC2782: ("piano_pre_row0_r", 0x3F91EB85, 1.14),
    0xC2790: ("piano_pre_row1_l", 0x3F91EB85, 1.14),
    0xC2791: ("piano_pre_row1_r", 0x3F91EB85, 1.14),
    0xC279F: ("synth_pre_row2_l", 0x3E800000, 0.25),
    0xC27A0: ("synth_pre_row2_r", 0x3E800000, 0.25),
    0xC27AE: ("synth_pre_row3_l", 0x3E800000, 0.25),
    0xC27AF: ("synth_pre_row3_r", 0x3E800000, 0.25),
    0xC27BD: ("synth_pre_row4_l", 0x3E800000, 0.25),
    0xC27BE: ("synth_pre_row4_r", 0x3E800000, 0.25),
    0xC27CC: ("piano_post_row5_l", *PIANO_POST),
    0xC27CD: ("piano_post_row5_r", *PIANO_POST),
    0xC27DB: ("piano_post_row6_l", *PIANO_POST),
    0xC27DC: ("piano_post_row6_r", *PIANO_POST),
    0xC27EA: ("synth_post_row7_l", *SYNTH_POST),
    0xC27EB: ("synth_post_row7_r", *SYNTH_POST),
    0xC27F9: ("synth_post_row8_l", *SYNTH_POST),
    0xC27FA: ("synth_post_row8_r", *SYNTH_POST),
    0xC2808: ("synth_post_row9_l", *SYNTH_POST),
    0xC2809: ("synth_post_row9_r", *SYNTH_POST),
}

#: Expected organ boot words in PNO core 1 `boot_log.jsonl`: mute sentinel (-0.05) * gain word.
MUTE_SENTINEL = -0.05
ORGAN_SECOND_BOOT = f32_to_u32(f32_from_u32(f32_to_u32(MUTE_SENTINEL)) * ORGAN_SECOND)
PNO1_BOOT_WORDS: dict[int, tuple[str, int, float]] = {
    0xB2ECF: ("organ_chain_l", 0xBDA3D70B, 1.6),
    0xB2ED0: ("organ_chain_r", 0xBDA3D70B, 1.6),
    0xB2FF0: ("organ_second_l", ORGAN_SECOND_BOOT, ORGAN_SECOND),
    0xB2FF1: ("organ_second_r", ORGAN_SECOND_BOOT, ORGAN_SECOND),
}

#: FX core 1 master gain word `DM(0xB651A)`.
FX_MASTER_DM_ADDR = 0xB651A
FX_MASTER_GAIN_WORD = RUST["FX_MASTER_GAIN_WORD"]

#: Clean-drive routine 16-bit VISA addresses in FX1, FX2, and PNO1 flat SRAM images.
CLEAN_DRIVE_PCS = {
    "fx1": 0x12500A,
    "fx2": 0x124696,
    "pno1": 0x125371,
}
CLEAN_DRIVE_MIN_PREFIX = 692
CLEAN_DRIVE_INSTALL_PC = 0xC021CED0
CLEAN_DRIVE_EXPECTED_COUNTS = {
    ("FX", 1, 0x12500A): 5,
    ("PNO", 1, 0x125371): 1,
}

DEFAULT_LLE_DIRS = (ROOT / ".reference" / "lle166",)


def dm_word_le(sram: bytes, dm_addr: int) -> int:
    return struct.unpack_from("<I", sram, dm_addr * 4)[0]


def identical_prefix_len(buffers: list[bytes], limit: int = 1000) -> int:
    """Length of the common leading byte prefix across all buffers, capped at `limit`."""
    if not buffers:
        return 0
    bound = min(limit, *(len(b) for b in buffers))
    for i in range(bound):
        b0 = buffers[0][i]
        if any(buf[i] != b0 for buf in buffers[1:]):
            return i
    return bound


def verify_boot_log(boot_log_path: Path) -> list[dict[str, object]]:
    """Verify delay-bus gain words and clean-drive routine install counts from `boot_log.jsonl`."""
    fx1_seen: dict[int, int] = {}
    pno1_seen: dict[int, int] = {}
    install_counts: dict[tuple[str, int, int], int] = {k: 0 for k in CLEAN_DRIVE_EXPECTED_COUNTS}

    with boot_log_path.open(encoding="utf-8") as fh:
        for line in fh:
            if not line.strip():
                continue
            rec = json.loads(line)
            chip = rec.get("chip")
            core = rec.get("core")
            dm_str = rec.get("dm")
            w2_str = rec.get("w2")
            pc_str = rec.get("pc")
            if not (dm_str and w2_str):
                continue
            dm = int(dm_str, 16)
            w2 = int(w2_str, 16)
            if chip == "FX" and core == 1 and dm in FX1_BOOT_WORDS:
                fx1_seen[dm] = w2
            elif chip == "PNO" and core == 1 and dm in PNO1_BOOT_WORDS:
                pno1_seen[dm] = w2
            key = (chip, core, w2)
            if key in install_counts and pc_str and int(pc_str, 16) == CLEAN_DRIVE_INSTALL_PC:
                install_counts[key] += 1

    results: list[dict[str, object]] = []
    for dm, (label, want_word, want_val) in sorted(FX1_BOOT_WORDS.items()):
        got = fx1_seen.get(dm)
        ok = got == want_word
        err = None if got is None else abs(f32_from_u32(got) - want_val)
        results.append(
            {
                "check": f"fx1_boot:{label}",
                "addr": f"{dm:#x}",
                "ok": ok,
                "want": f"{want_word:#010x}",
                "got": None if got is None else f"{got:#010x}",
                "abs_err": err,
            }
        )

    for dm, (label, want_word, want_gain) in sorted(PNO1_BOOT_WORDS.items()):
        got = pno1_seen.get(dm)
        ok = got == want_word
        err = None if got is None else abs((f32_from_u32(got) / MUTE_SENTINEL) - want_gain)
        results.append(
            {
                "check": f"pno1_boot:{label}",
                "addr": f"{dm:#x}",
                "ok": ok,
                "want": f"{want_word:#010x}",
                "got": None if got is None else f"{got:#010x}",
                "abs_err": err,
            }
        )

    for (chip, core, pc), want_count in sorted(CLEAN_DRIVE_EXPECTED_COUNTS.items()):
        got_count = install_counts[(chip, core, pc)]
        results.append(
            {
                "check": f"clean_drive_install:{chip}{core}:{pc:#x}",
                "addr": f"{CLEAN_DRIVE_INSTALL_PC:#x}",
                "ok": got_count == want_count,
                "want": want_count,
                "got": got_count,
                "abs_err": abs(got_count - want_count),
            }
        )
    return results


def verify_sram(lle_dir: Path) -> list[dict[str, object]]:
    """Verify `FX_MASTER_GAIN_WORD` and clean-drive routine byte-identity across SRAM images."""
    fx1 = (lle_dir / "FX" / "core1_sram.bin").read_bytes()
    fx2 = (lle_dir / "FX" / "core2_sram.bin").read_bytes()
    pno1 = (lle_dir / "PNO" / "core1_sram.bin").read_bytes()

    master = dm_word_le(fx1, FX_MASTER_DM_ADDR)
    slices = [
        fx1[2 * CLEAN_DRIVE_PCS["fx1"] :],
        fx2[2 * CLEAN_DRIVE_PCS["fx2"] :],
        pno1[2 * CLEAN_DRIVE_PCS["pno1"] :],
    ]
    prefix = identical_prefix_len(slices)
    return [
        {
            "check": "fx1_sram:master_gain_word",
            "addr": f"{FX_MASTER_DM_ADDR:#x}",
            "ok": master == FX_MASTER_GAIN_WORD,
            "want": f"{FX_MASTER_GAIN_WORD:#010x}",
            "got": f"{master:#010x}",
            "abs_err": abs(f32_from_u32(master) - f32_from_u32(FX_MASTER_GAIN_WORD)),
        },
        {
            "check": "sram:clean_drive_identical_prefix",
            "addr": "fx1:0x12500a=fx2:0x124696=pno1:0x125371",
            "ok": prefix >= CLEAN_DRIVE_MIN_PREFIX,
            "want": CLEAN_DRIVE_MIN_PREFIX,
            "got": prefix,
            "abs_err": max(0, CLEAN_DRIVE_MIN_PREFIX - prefix),
        },
    ]


def verify_all(lle_dir: Path) -> list[dict[str, object]]:
    return verify_boot_log(lle_dir / "boot_log.jsonl") + verify_sram(lle_dir)


def resolve_lle_dir(explicit: Path | None) -> Path | None:
    if explicit is not None:
        return explicit if explicit.is_dir() else None
    for candidate in DEFAULT_LLE_DIRS:
        if candidate.is_dir():
            return candidate
    return None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--lle-dir", type=Path, default=None)
    args = ap.parse_args(argv)
    lle_dir = resolve_lle_dir(args.lle_dir)
    if lle_dir is None:
        print("LLE directory not found; pass --lle-dir PATH", file=sys.stderr)
        return 2
    results = verify_all(lle_dir)
    failed = [r for r in results if not r["ok"]]
    for r in results:
        status = "PASS" if r["ok"] else "FAIL"
        err = r["abs_err"]
        err_s = f"{err:.3e}" if isinstance(err, float) else str(err)
        print(f"{status}  {r['check']:42s} got={r['got']} want={r['want']} err={err_s}")
    print(f"Summary: {len(results) - len(failed)}/{len(results)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
