#!/usr/bin/env python3
"""Verify organ rotary, types, and Vox timeline constants directly from Rust source.

Parses constants and match arms directly from:
- ``crates/nord-core/src/organ/types.rs`` (`ROTARY_CROSSOVER_HZ`, `ROTARY_BASS_HORN_BALANCES`,
  `OrganModel::firmware_value`)
- ``crates/nord-core/src/organ/vox_timeline.rs`` (`TICK_SECONDS`, `on_delay`, `off_delay`)
- ``crates/nord-core/src/organ/rotary_cabinet.rs`` (`SHELF_HZ`, `SHELF_DB`, `LP_HZ`, `LP_Q`)

Checks committed research data (`docs/research/data/`) and, when available, the local unpacked
OS v1.66 ARM image (`target/fw_unpacked/bank0_CODE.bin`):
- `0xC02C20D8` balance names vs `ROTARY_BASS_HORN_BALANCES` (VERIFIED)
- `0xC02C75F4` model names vs `OrganModel::firmware_value` (VERIFIED)
- `0xC0050328` (`24_000_000`) and `0xC0069DB4` (`24_000`) vs `TICK_SECONDS` (VERIFIED timer rate;
  physical 24 MHz crystal remains ASSUMED)
- `0xC00DB130` and `0xC00E0098` (`800.0f32`): checks that both PC-relative `ldr` sites feed a
  300-entry (`cmp r0, #0x12c`) table lookup into `0xC02B6020 + 0x4c` rather than a rotary crossover
  filter, keeping `ROTARY_CROSSOVER_HZ` marked ASSUMED.

No firmware bytes or disassembly text are stored here (D20/D128).

    uv run python tools/verify_organ_rotary_vox.py
    uv run python tools/verify_organ_rotary_vox.py --code target/fw_unpacked/bank0_CODE.bin
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARM_BASE = 0xC0000000

DEFAULT_TYPES_RS = ROOT / "crates/nord-core/src/organ/types.rs"
DEFAULT_VOX_RS = ROOT / "crates/nord-core/src/organ/vox_timeline.rs"
DEFAULT_CAB_RS = ROOT / "crates/nord-core/src/organ/rotary_cabinet.rs"
DEFAULT_MODELS_CSV = ROOT / "docs/research/data/organ-model-paths.csv"
DEFAULT_TIMERS_JSON = ROOT / "docs/research/data/arm-tick-timers.json"
DEFAULT_KEYDELAY_JSON = ROOT / "docs/research/data/arm-tick-keydelay.json"
DEFAULT_KEYDOWN_CSV = ROOT / "docs/research/data/keydown-organ-keys.csv"
DEFAULT_CODE_BIN = ROOT / "target/fw_unpacked/bank0_CODE.bin"

# Known v1.66 ARM addresses (no raw bytes/disassembly stored).
BALANCES_VA = 0xC02C20D8
MODEL_NAMES_VA = 0xC02C75F4
CLOCK_24MHZ_VA = 0xC0050328
TICK_24KHZ_VA = 0xC0069DB4
LITERAL_800_VAS = (0xC00DB130, 0xC00E0098)
TABLE_300_BASE_VA = 0xC02B6020
TABLE_300_OFFSET = 0x4C
TABLE_300_LEN = 300
CMP_R0_300 = 0xE3500F4B  # cmp r0, #0x12c (300)
LDR_PC_REL_MASK = 0x0F7F0000
LDR_PC_REL_VAL = 0x051F0000


@dataclass(frozen=True)
class ParsedOrganConstants:
    rotary_crossover_hz: float
    rotary_balances: tuple[tuple[float, float], ...]
    model_values: dict[str, int]
    tick_seconds: float
    on_delays: dict[int, int]
    off_delays: dict[int, int]
    cabinet_empirical: dict[str, float]


def _parse_f32_const(src: str, name: str) -> float:
    m = re.search(rf"\bpub\s+const\s+{re.escape(name)}\s*:\s*f32\s*=\s*([0-9_.\-+eE]+)\s*;", src)
    if not m:
        raise ValueError(f"missing f32 constant {name}")
    return float(m.group(1).replace("_", ""))


def _parse_tick_seconds(src: str) -> float:
    m = re.search(
        r"\bconst\s+TICK_SECONDS\s*:\s*f32\s*=\s*([0-9_.\-+]+)\s*/\s*([0-9_.\-+]+)\s*;",
        src,
    )
    if not m:
        raise ValueError("missing TICK_SECONDS fraction expression")
    num = float(m.group(1).replace("_", ""))
    den = float(m.group(2).replace("_", ""))
    if den == 0.0:
        raise ValueError("TICK_SECONDS denominator is zero")
    return num / den


def _parse_balances(src: str) -> tuple[tuple[float, float], ...]:
    m = re.search(
        r"\bpub\s+const\s+ROTARY_BASS_HORN_BALANCES\s*:\s*\[\(f32,\s*f32\);\s*5\]\s*=\s*\[(.*?)\];",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError("missing ROTARY_BASS_HORN_BALANCES")
    pairs = re.findall(r"\(\s*([0-9_.]+)\s*,\s*([0-9_.]+)\s*\)", m.group(1))
    if len(pairs) != 5:
        raise ValueError(f"expected 5 balance pairs, got {len(pairs)}")
    return tuple((float(a.replace("_", "")), float(b.replace("_", ""))) for a, b in pairs)


def _parse_model_values(src: str) -> dict[str, int]:
    m = re.search(
        r"\bpub\s+const\s+fn\s+firmware_value\b.*?match\s+self\s*\{(.*?)\}",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError("missing OrganModel::firmware_value")
    out = {name: int(val) for name, val in re.findall(r"Self::(\w+)\s*=>\s*(\d+)", m.group(1))}
    if not out:
        raise ValueError("no match arms parsed in OrganModel::firmware_value")
    return out


def _parse_slot_delay_fn(src: str, fn_name: str, default_slots: tuple[int, ...]) -> dict[int, int]:
    m = re.search(
        rf"\bfn\s+{re.escape(fn_name)}\s*\(\s*slot\s*:\s*usize\s*\)\s*->\s*u32\s*\{{(.*?)\}}",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError(f"missing function {fn_name}")
    arms = re.findall(r"([0-9_.\s=]+|_)\s*=>\s*(\d+)", m.group(1))
    if not arms:
        raise ValueError(f"no match arms parsed in {fn_name}")

    def eval_slot(slot: int) -> int:
        for pat, val in arms:
            pat = pat.strip()
            if pat == "_":
                return int(val)
            rm = re.fullmatch(r"(\d+)\.\.=(\d+)", pat)
            if rm and int(rm.group(1)) <= slot <= int(rm.group(2)):
                return int(val)
            if pat.isdigit() and int(pat) == slot:
                return int(val)
        raise ValueError(f"{fn_name} did not match slot {slot}")

    return {s: eval_slot(s) for s in default_slots}


def parse_rust_constants(
    types_rs: Path = DEFAULT_TYPES_RS,
    vox_rs: Path = DEFAULT_VOX_RS,
    cab_rs: Path = DEFAULT_CAB_RS,
) -> ParsedOrganConstants:
    """Parse all target constants directly from the Rust source files."""
    types_src = types_rs.read_text(encoding="utf-8")
    vox_src = vox_rs.read_text(encoding="utf-8")
    cab_src = cab_rs.read_text(encoding="utf-8")

    default_slots = (0, 2, 5, 10)
    cab = {
        name: _parse_f32_const(cab_src, name) for name in ("SHELF_HZ", "SHELF_DB", "LP_HZ", "LP_Q")
    }
    return ParsedOrganConstants(
        rotary_crossover_hz=_parse_f32_const(types_src, "ROTARY_CROSSOVER_HZ"),
        rotary_balances=_parse_balances(types_src),
        model_values=_parse_model_values(types_src),
        tick_seconds=_parse_tick_seconds(vox_src),
        on_delays=_parse_slot_delay_fn(vox_src, "on_delay", default_slots),
        off_delays=_parse_slot_delay_fn(vox_src, "off_delay", default_slots),
        cabinet_empirical=cab,
    )


def verify_research_data(
    consts: ParsedOrganConstants,
    models_csv: Path = DEFAULT_MODELS_CSV,
    timers_json: Path = DEFAULT_TIMERS_JSON,
    keydelay_json: Path = DEFAULT_KEYDELAY_JSON,
    keydown_csv: Path = DEFAULT_KEYDOWN_CSV,
) -> list[str]:
    """Check parsed Rust constants against committed docs/research/data/ fixtures."""
    notes: list[str] = []

    # 1. Organ model firmware values vs organ-model-paths.csv (layer 0)
    with models_csv.open(encoding="utf-8", newline="") as f:
        rows = {
            r["name"]: int(r["model"])
            for r in csv.DictReader(f)
            if r["layer"] == "0" and r["name"] in consts.model_values
        }
    for name, val in consts.model_values.items():
        if rows.get(name) != val:
            raise ValueError(f"model {name}: Rust firmware_value={val}, CSV={rows.get(name)}")
    notes.append(f"PASS models_csv: {len(consts.model_values)} models match layer 0")

    # 2. Timer0 PRD34 == 1000 in arm-tick-timers.json
    timers = json.loads(timers_json.read_text(encoding="utf-8"))
    prd34_writes = [w[2] for w in timers["timers"]["writes"] if w[1] == 28]
    if 1000 not in prd34_writes:
        raise ValueError(f"PRD34=1000 not found in {timers_json}: {prd34_writes}")
    expected_tick = 1.0 / 24_000.0
    if abs(consts.tick_seconds - expected_tick) > 1e-12:
        raise ValueError(f"TICK_SECONDS={consts.tick_seconds} != 1/24000 ({expected_tick})")
    notes.append("PASS timers_json: PRD34=1000 matches TICK_SECONDS=1/24000")

    # 3. Vox key-down ticks vs arm-tick-keydelay.json
    kd = json.loads(keydelay_json.read_text(encoding="utf-8"))
    want_on_groups = sorted(set(consts.on_delays.values()))
    for run in kd["runs"]:
        got = sorted(t for t in run["message_ticks"] if t < 100)
        if got != want_on_groups:
            raise ValueError(
                f"keydelay per_tick={run['per_tick']}: got {got}, Rust on_delay={want_on_groups}"
            )
    notes.append(f"PASS keydelay_json: all runs match on_delay groups {want_on_groups}")

    # 4. Vox key-down & key-up multisets vs keydown-organ-keys.csv (model 1, >=24 notes)
    by_phase: dict[str, dict[tuple[int, int], list[int]]] = {"on": {}, "off": {}}
    with keydown_csv.open(encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            if r["model"] != "1" or r["phase"] not in by_phase:
                continue
            word = int(r["dm_word"], 16)
            if not (0x95E46 <= word < 0x95E46 + 96):
                continue
            key = (int(r["note"]), int(r["velocity"]))
            by_phase[r["phase"]].setdefault(key, []).append(int(r["tick"]))

    for phase, mapping in (("on", consts.on_delays), ("off", consts.off_delays)):
        notes_map = by_phase[phase]
        if len(notes_map) < 24:
            raise ValueError(f"keydown_csv {phase}: expected >=24 notes, got {len(notes_map)}")
        want = sorted(mapping.values())
        for key, ticks in notes_map.items():
            if sorted(ticks) != want:
                raise ValueError(f"keydown_csv {phase} {key}: got {sorted(ticks)}, Rust={want}")
    notes.append(
        f"PASS keydown_csv: {len(by_phase['on'])} on / {len(by_phase['off'])} off notes match"
    )

    # 5. Cabinet empirical surrogates are finite and documented as EMPIRICAL
    for name, val in consts.cabinet_empirical.items():
        if not math.isfinite(val):
            raise ValueError(f"rotary_cabinet.{name} is not finite: {val}")
    notes.append("SKIP rotary_cabinet: EMPIRICAL biquad surrogates (no firmware counterpart)")
    return notes


def _pc_rel_ldr_refs(code: bytes, target_off: int) -> list[int]:
    refs: list[int] = []
    for off in range(0, len(code) - 3, 4):
        w = struct.unpack_from("<I", code, off)[0]
        if (w & LDR_PC_REL_MASK) == LDR_PC_REL_VAL:
            imm = w & 0xFFF
            up = (w >> 23) & 1
            addr = (off + 8 + imm) if up else (off + 8 - imm)
            if addr == target_off:
                refs.append(off)
    return refs


def check_literal_800_is_table_multiplier(code: bytes, lit_va: int) -> tuple[bool, int]:
    """Return (is_table_lookup_300, ref_count) for an 800.0f32 literal in ARM code."""
    target_off = lit_va - ARM_BASE
    if target_off < 0 or target_off + 4 > len(code):
        raise ValueError(f"literal {lit_va:#x} outside code image")
    lit_val = struct.unpack_from("<f", code, target_off)[0]
    if lit_val != 800.0:
        raise ValueError(f"expected 800.0 at {lit_va:#x}, got {lit_val}")
    refs = _pc_rel_ldr_refs(code, target_off)
    if not refs:
        return (False, 0)
    matched = 0
    for ref_off in refs:
        window_end = min(len(code), ref_off + 24)
        words = [struct.unpack_from("<I", code, o)[0] for o in range(ref_off, window_end - 3, 4)]
        if CMP_R0_300 in words:
            matched += 1
    return (matched == len(refs), len(refs))


def verify_arm_image(consts: ParsedOrganConstants, code_bin: Path) -> list[str]:
    """Verify ARM v1.66 literals and disprove 0xC00DB130/0xC00E0098 as crossover."""
    code = code_bin.read_bytes()
    notes: list[str] = []

    # 1. Rotary balance names at 0xC02C20D8
    for i, (bass, horn) in enumerate(consts.rotary_balances):
        off = (BALANCES_VA - ARM_BASE) + 8 * i
        raw = code[off : off + 8].split(b"\x00", 1)[0].decode("ascii")
        want = f"{bass * 100:.0f}/{horn * 100:.0f}"
        if raw != want:
            raise ValueError(
                f"balance[{i}] at {BALANCES_VA + 8 * i:#x}: image={raw!r}, Rust={want!r}"
            )
    notes.append("PASS arm_balances: 5/5 strings at 0xC02C20D8 match Rust")

    # 2. Organ model names at 0xC02C75F4
    pool = code[MODEL_NAMES_VA - ARM_BASE : MODEL_NAMES_VA - ARM_BASE + 64]
    names = [s.decode("ascii") for s in pool.split(b"\x00") if s]
    for name, val in consts.model_values.items():
        if val >= len(names) or names[val] != name:
            got = names[val] if val < len(names) else None
            raise ValueError(f"model[{val}] at {MODEL_NAMES_VA:#x}: image={got!r}, Rust={name!r}")
    notes.append(f"PASS arm_models: {len(consts.model_values)}/5 names at 0xC02C75F4 match Rust")

    # 3. 24 MHz clock constant and 24 kHz timer rate literal
    clk = struct.unpack_from("<I", code, CLOCK_24MHZ_VA - ARM_BASE)[0]
    tick_hz = struct.unpack_from("<I", code, TICK_24KHZ_VA - ARM_BASE)[0]
    if clk != 24_000_000 or tick_hz != 24_000:
        raise ValueError(f"unexpected timer literals: clk={clk}, tick_hz={tick_hz}")
    if abs(consts.tick_seconds - (1.0 / tick_hz)) > 1e-12:
        raise ValueError(f"TICK_SECONDS={consts.tick_seconds} != 1/{tick_hz}")
    notes.append("PASS arm_timer: 0xC0050328=24_000_000 and 0xC0069DB4=24_000 match TICK_SECONDS")

    # 4. Disprove 0xC00DB130 and 0xC00E0098 as rotary crossover (both index 300-byte table)
    tbl_off = (TABLE_300_BASE_VA - ARM_BASE) + TABLE_300_OFFSET
    tbl = code[tbl_off : tbl_off + TABLE_300_LEN]
    if len(tbl) != TABLE_300_LEN or min(tbl) != 0 or max(tbl) != 39:
        raise ValueError(f"unexpected 300-byte table at {TABLE_300_BASE_VA + TABLE_300_OFFSET:#x}")
    for lit_va in LITERAL_800_VAS:
        is_tbl, ref_count = check_literal_800_is_table_multiplier(code, lit_va)
        if not is_tbl or ref_count == 0:
            raise ValueError(f"{lit_va:#x} did not match 300-entry table lookup pattern")
    notes.append(
        "INFO arm_crossover_800: 0xC00DB130 & 0xC00E0098 are 300-entry table multipliers "
        "(0xC02B6020+0x4c, values 0..39), NOT rotary crossover "
        f"(Rust={consts.rotary_crossover_hz} Hz ASSUMED)"
    )
    return notes


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--types-rs", type=Path, default=DEFAULT_TYPES_RS)
    parser.add_argument("--vox-rs", type=Path, default=DEFAULT_VOX_RS)
    parser.add_argument("--cab-rs", type=Path, default=DEFAULT_CAB_RS)
    parser.add_argument(
        "--code",
        type=Path,
        default=None,
        help="Path to unpacked v1.66 bank0_CODE.bin (fails if explicitly passed and missing)",
    )
    args = parser.parse_args(argv)

    try:
        consts = parse_rust_constants(args.types_rs, args.vox_rs, args.cab_rs)
        for line in verify_research_data(consts):
            print(line)

        if args.code is not None:
            if not args.code.is_file():
                print(f"FAIL: explicit --code file does not exist: {args.code}", file=sys.stderr)
                return 1
            code_path = args.code
        elif DEFAULT_CODE_BIN.is_file():
            code_path = DEFAULT_CODE_BIN
        else:
            print(f"SKIP arm_image: {DEFAULT_CODE_BIN} not present")
            return 0

        for line in verify_arm_image(consts, code_path):
            print(line)
    except ValueError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
