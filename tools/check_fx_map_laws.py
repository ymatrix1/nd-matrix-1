#!/usr/bin/env python3
"""Verify closed-form laws and constants in crates/nord-core/src/fx/fw_map.rs.

Parses the constants, 13-node tone tables, and closed-form formulas directly from
crates/nord-core/src/fx/fw_map.rs (so source drift fails the check) and compares
them against the committed ARM captures:
- docs/research/data/fx-param-fits.csv (delay, compressor, amp drive, all-pass, 13-node tone)
- docs/research/data/fx-reverb-amt.csv (all 128 kRvbAmt dry/wet pairs)
- docs/research/data/fx-small-id-laws.csv (kCmpResponse q16 words)

Optionally cross-checks local firmware images/logs (never committed, D20/D128):
- --bank0 <bank0_CODE.bin>: offsets 0x12788, 0x1278C, 0x12790
- --boot-log <boot_log.jsonl>: ARM boot writes to DM(0xB0148..0xB014B)
- --core1 <core1_sram.bin>: static init words at DM(0xB0148..0xB014B)

Outputs only derived pass/fail statuses and measured errors (no raw bytes/disassembly).
"""

from __future__ import annotations

import argparse
import csv
import json
import math
import re
import struct
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FW_MAP_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_map.rs"
DATA_DIR = ROOT / "docs" / "research" / "data"
PARAM_FITS_CSV = DATA_DIR / "fx-param-fits.csv"
REVERB_AMT_CSV = DATA_DIR / "fx-reverb-amt.csv"
SMALL_ID_CSV = DATA_DIR / "fx-small-id-laws.csv"

TOL_REL = 1.0e-5
TOL_REVERB = 1.5e-7
TOL_EQUAL_POWER = 2.5e-7


@dataclass(frozen=True)
class FwMapSource:
    cmp_attack_words: tuple[int, int]
    cmp_release_words: tuple[int, int]
    cmp_attack_right: int
    cmp_release_right: int
    tone_counts: tuple[int, ...]
    tone_shelf_gain: tuple[int, ...]
    tone_shelf_pole: tuple[int, ...]
    tone_bass_smoother: tuple[int, ...]
    delay_send_div: float
    delay_dry_bias: float
    delay_dry_div: float
    delay_feedback_div: float
    reverb_send_div: float
    reverb_send_max_v: float
    reverb_send_bias: float
    cmp_threshold_scale: float
    cmp_threshold_div: float
    cmp_makeup_base: float
    cmp_makeup_scale: float
    cmp_makeup_div: float
    amp_drive_div: float
    allpass_rate_base: int
    allpass_rate_step: int
    allpass_wet_div: float
    allpass_dry_base: float
    allpass_dry_div: float

    def bank0_cmp_offsets(self) -> dict[int, int]:
        return {
            0x12788: self.cmp_attack_words[0],
            0x1278C: self.cmp_release_words[0],
            0x12790: self.cmp_release_right,
        }

    def boot_cmp_dm(self) -> dict[str, int]:
        return {
            "0xb0148": self.cmp_attack_words[0],
            "0xb0149": self.cmp_attack_right,
            "0xb014a": self.cmp_release_words[0],
            "0xb014b": self.cmp_release_right,
        }

    def delay_send(self, v: float) -> float:
        t = v / self.delay_send_div
        return min(1.0, t * t)

    def delay_dry(self, v: float) -> float:
        d = self.delay_dry_bias - v / self.delay_dry_div
        return min(1.0, d * d)

    def delay_feedback(self, v: float) -> float:
        return v / self.delay_feedback_div

    def reverb_send(self, v: float) -> float:
        if v >= self.reverb_send_max_v:
            return 1.0
        x = v / self.reverb_send_div
        return x * x * (self.reverb_send_bias - x)

    def reverb_dry(self, v: float) -> float:
        w = self.reverb_send(v)
        return math.sqrt(max(0.0, 1.0 - w * w))

    def cmp_threshold(self, v: float) -> float:
        return self.cmp_threshold_scale * v / self.cmp_threshold_div

    def cmp_makeup(self, v: float) -> float:
        u = v / self.cmp_makeup_div
        return self.cmp_makeup_base + self.cmp_makeup_scale * u * u

    def amp_drive_target(self, v: float) -> float:
        return v / self.amp_drive_div

    def allpass_rate(self, v: int) -> int:
        return self.allpass_rate_base + self.allpass_rate_step * v

    def allpass_wet(self, v: float) -> float:
        return v / self.allpass_wet_div

    def allpass_dry(self, v: float) -> float:
        return self.allpass_dry_base - v / self.allpass_dry_div


def f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def f32_bits(value: float) -> int:
    return struct.unpack("<I", struct.pack("<f", value))[0]


def _extract_fn_body(text: str, name: str) -> str:
    m = re.search(rf"pub\s+fn\s+{re.escape(name)}\b[^{{]*\{{", text, re.S)
    if not m:
        raise ValueError(f"missing Rust function {name!r} in fw_map.rs")
    start = m.end()
    depth = 1
    for i in range(start, len(text)):
        ch = text[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return text[start:i]
    raise ValueError(f"unterminated Rust function {name!r} in fw_map.rs")


def _extract_const_array_body(text: str, name: str) -> str:
    m = re.search(rf"const\s+{re.escape(name)}\s*:[^=]*=\s*\[([^\]]*)\];", text, re.S)
    if not m:
        raise ValueError(f"missing Rust const array {name!r} in fw_map.rs")
    return m.group(1)


def _parse_hex_words(body: str, name: str, expected_len: int) -> tuple[int, ...]:
    vals = tuple(int(tok.replace("_", ""), 16) for tok in re.findall(r"0x[0-9A-Fa-f_]+", body))
    if len(vals) != expected_len:
        raise ValueError(f"{name}: expected {expected_len} hex words, got {len(vals)}")
    return vals


def _parse_f32_from_bits_table(text: str, name: str, expected_len: int = 13) -> tuple[int, ...]:
    body = _extract_const_array_body(text, name)
    vals = tuple(
        int(tok.replace("_", ""), 16)
        for tok in re.findall(r"f32::from_bits\(\s*(0x[0-9A-Fa-f_]+)\s*\)", body)
    )
    if len(vals) != expected_len:
        raise ValueError(f"{name}: expected {expected_len} f32::from_bits entries, got {len(vals)}")
    return vals


def _parse_int_table(text: str, name: str, expected_len: int = 13) -> tuple[int, ...]:
    body = _extract_const_array_body(text, name)
    vals = tuple(int(tok.replace("_", "")) for tok in re.findall(r"-?\d[\d_]*", body))
    if len(vals) != expected_len:
        raise ValueError(f"{name}: expected {expected_len} integers, got {len(vals)}")
    return vals


def _require_match(pattern: str, text: str, label: str) -> re.Match[str]:
    m = re.search(pattern, text, re.S)
    if not m:
        raise ValueError(f"could not parse {label} from fw_map.rs")
    return m


def parse_fw_map_rs(path: Path = FW_MAP_RS) -> FwMapSource:
    text = path.read_text(encoding="utf-8")
    # Restrict parsing to production code before `#[cfg(test)]`.
    prod = text.split("#[cfg(test)]", 1)[0]

    cmp_attack_words = _parse_hex_words(
        _extract_const_array_body(prod, "CMP_RESPONSE_ATTACK_WORDS"),
        "CMP_RESPONSE_ATTACK_WORDS",
        2,
    )
    cmp_release_words = _parse_hex_words(
        _extract_const_array_body(prod, "CMP_RESPONSE_RELEASE_WORDS"),
        "CMP_RESPONSE_RELEASE_WORDS",
        2,
    )
    atk_right = float(
        _require_match(
            r"const\s+CMP_ATTACK\s*:[^=]*=\s*\[\s*f32::from_bits\(CMP_RESPONSE_ATTACK_WORDS\[0\]\)\s*,\s*(-?\d+(?:\.\d+)?)\s*\]\s*;",
            prod,
            "CMP_ATTACK right word",
        ).group(1)
    )
    rel_right = float(
        _require_match(
            r"const\s+CMP_RELEASE\s*:[^=]*=\s*\[\s*f32::from_bits\(CMP_RESPONSE_RELEASE_WORDS\[0\]\)\s*,\s*(-?\d+(?:\.\d+)?)\s*\]\s*;",
            prod,
            "CMP_RELEASE right word",
        ).group(1)
    )

    tone_counts = _parse_int_table(prod, "TONE_COUNTS", 13)
    tone_shelf_gain = _parse_f32_from_bits_table(prod, "TONE_SHELF_GAIN", 13)
    tone_shelf_pole = _parse_f32_from_bits_table(prod, "TONE_SHELF_POLE_PIANO", 13)
    tone_bass_smoother = _parse_f32_from_bits_table(prod, "TONE_BASS_SMOOTHER_PIANO", 13)

    dly_send_m = _require_match(
        r"\(\s*\(v\s*/\s*(\d+(?:\.\d+)?)\)\s*\*\s*\(v\s*/\s*(\d+(?:\.\d+)?)\)\s*\)\.min\(1\.0\)",
        _extract_fn_body(prod, "delay_send"),
        "delay_send",
    )
    if dly_send_m.group(1) != dly_send_m.group(2):
        raise ValueError("delay_send uses mismatched divisors")

    dly_dry_m = _require_match(
        r"let\s+d\s*=\s*(\d+(?:\.\d+)?)\s*-\s*v\s*/\s*(\d+(?:\.\d+)?)\s*;\s*\(d\s*\*\s*d\)\.min\(1\.0\)",
        _extract_fn_body(prod, "delay_dry"),
        "delay_dry",
    )
    dly_fb_m = _require_match(
        r"v\s*/\s*(\d+(?:\.\d+)?)",
        _extract_fn_body(prod, "delay_feedback"),
        "delay_feedback",
    )
    rvb_body = _extract_fn_body(prod, "reverb_send")
    rvb_max_m = _require_match(r"v\s*>=\s*(\d+(?:\.\d+)?)", rvb_body, "reverb_send clamp")
    rvb_x_m = _require_match(
        r"let\s+x\s*=\s*v\s*/\s*(\d+(?:\.\d+)?)\s*;", rvb_body, "reverb_send x"
    )
    rvb_poly_m = _require_match(
        r"x\s*\*\s*x\s*\*\s*\(\s*(\d+(?:\.\d+)?)\s*-\s*x\s*\)",
        rvb_body,
        "reverb_send poly",
    )
    cmp_thr_m = _require_match(
        r"(-?\d+(?:\.\d+)?)\s*\*\s*v\s*/\s*(\d+(?:\.\d+)?)",
        _extract_fn_body(prod, "cmp_threshold"),
        "cmp_threshold",
    )
    cmp_mk_body = _extract_fn_body(prod, "cmp_makeup")
    cmp_u_m = _require_match(
        r"let\s+u\s*=\s*v\s*/\s*(\d+(?:\.\d+)?)\s*;", cmp_mk_body, "cmp_makeup u"
    )
    cmp_mk_m = _require_match(
        r"(\d+(?:\.\d+)?)\s*\+\s*(\d+(?:\.\d+)?)\s*\*\s*u\s*\*\s*u",
        cmp_mk_body,
        "cmp_makeup poly",
    )
    amp_drv_m = _require_match(
        r"v\s*/\s*(\d+(?:\.\d+)?)",
        _extract_fn_body(prod, "amp_drive_target"),
        "amp_drive_target",
    )
    ap_rate_m = _require_match(
        r"(\d[\d_]*)\s*\+\s*(\d[\d_]*)\s*\*\s*v",
        _extract_fn_body(prod, "allpass_rate"),
        "allpass_rate",
    )
    ap_wet_m = _require_match(
        r"v\s*/\s*(\d+(?:\.\d+)?)",
        _extract_fn_body(prod, "allpass_wet"),
        "allpass_wet",
    )
    ap_dry_m = _require_match(
        r"(\d+(?:\.\d+)?)\s*-\s*v\s*/\s*(\d+(?:\.\d+)?)",
        _extract_fn_body(prod, "allpass_dry"),
        "allpass_dry",
    )

    return FwMapSource(
        cmp_attack_words=(cmp_attack_words[0], cmp_attack_words[1]),
        cmp_release_words=(cmp_release_words[0], cmp_release_words[1]),
        cmp_attack_right=f32_bits(atk_right),
        cmp_release_right=f32_bits(rel_right),
        tone_counts=tone_counts,
        tone_shelf_gain=tone_shelf_gain,
        tone_shelf_pole=tone_shelf_pole,
        tone_bass_smoother=tone_bass_smoother,
        delay_send_div=float(dly_send_m.group(1)),
        delay_dry_bias=float(dly_dry_m.group(1)),
        delay_dry_div=float(dly_dry_m.group(2)),
        delay_feedback_div=float(dly_fb_m.group(1)),
        reverb_send_div=float(rvb_x_m.group(1)),
        reverb_send_max_v=float(rvb_max_m.group(1)),
        reverb_send_bias=float(rvb_poly_m.group(1)),
        cmp_threshold_scale=float(cmp_thr_m.group(1)),
        cmp_threshold_div=float(cmp_thr_m.group(2)),
        cmp_makeup_base=float(cmp_mk_m.group(1)),
        cmp_makeup_scale=float(cmp_mk_m.group(2)),
        cmp_makeup_div=float(cmp_u_m.group(1)),
        amp_drive_div=float(amp_drv_m.group(1)),
        allpass_rate_base=int(ap_rate_m.group(1).replace("_", "")),
        allpass_rate_step=int(ap_rate_m.group(2).replace("_", "")),
        allpass_wet_div=float(ap_wet_m.group(1)),
        allpass_dry_base=float(ap_dry_m.group(1)),
        allpass_dry_div=float(ap_dry_m.group(2)),
    )


def parse_samples(text: str) -> list[tuple[int, int]]:
    out: list[tuple[int, int]] = []
    for part in text.split(";"):
        v_str, _, w_str = part.partition(":")
        if v_str and w_str:
            out.append((int(v_str), int(w_str, 16)))
    return out


def worst_rel_error(samples: list[tuple[int, int]], form: Callable[[float], float]) -> float:
    vals = [f32(w) for _, w in samples]
    span = max(max(vals) - min(vals), 1.0e-9)
    return max(abs(form(float(v)) - w) / span for (v, _), w in zip(samples, vals, strict=True))


def find_series(
    rows: list[dict[str, str]],
    slot: str,
    typ: str,
    ident: str,
    lst: str,
    entry: str,
    ctx: str,
) -> list[tuple[int, int]]:
    full_id = f"Edt_Effects_{ident}"
    for r in rows:
        if (r["slot"], r["type"], r["id"], r["list"], r["entry"], r["ctx"]) == (
            slot,
            typ,
            full_id,
            lst,
            entry,
            ctx,
        ):
            return parse_samples(r["samples"])
    raise KeyError(f"missing series: {(slot, typ, full_id, lst, entry, ctx)}")


def check_param_fits(src: FwMapSource, csv_path: Path = PARAM_FITS_CSV) -> list[str]:
    with csv_path.open(encoding="utf-8", newline="") as fh:
        rows = list(csv.DictReader(fh))

    failures: list[str] = []
    float_cases = [
        ("Dly", "0", "kDlyMix", "0xc0279098", "0", "-27", "delay_send", src.delay_send),
        ("Dly", "0", "kDlyMix", "0xc0279098", "0", "4", "delay_dry", src.delay_dry),
        (
            "Dly",
            "0",
            "kDlyFbkAmt",
            "0xc0279098",
            "0",
            "-26",
            "delay_feedback_L",
            src.delay_feedback,
        ),
        (
            "Dly",
            "0",
            "kDlyFbkAmt",
            "0xc0279098",
            "0",
            "-25",
            "delay_feedback_R",
            src.delay_feedback,
        ),
        ("Cmp", "", "kCmpAmt", "0xc0441558", "0", "-27", "cmp_threshold", src.cmp_threshold),
        ("Cmp", "", "kCmpAmt", "0xc0441558", "0", "-28", "cmp_makeup", src.cmp_makeup),
        (
            "Amp",
            "7",
            "kAmpDrive",
            "0xc04438d8",
            "0",
            "-32",
            "amp_drive_target",
            src.amp_drive_target,
        ),
        ("Fx1", "2", "kFx1Amt", "0xc02bb030", "1", "-26", "allpass_wet_t2", src.allpass_wet),
        ("Fx1", "2", "kFx1Amt", "0xc02bb030", "1", "-25", "allpass_dry_t2", src.allpass_dry),
        ("Fx1", "3", "kFx1Amt", "0xc02bb030", "1", "-22", "allpass_wet_t3", src.allpass_wet),
        ("Fx1", "3", "kFx1Amt", "0xc02bb030", "1", "-25", "allpass_dry_t3", src.allpass_dry),
    ]
    for slot, typ, ident, lst, entry, ctx, label, fn in float_cases:
        samples = find_series(rows, slot, typ, ident, lst, entry, ctx)
        err = worst_rel_error(samples, fn)
        ok = err < TOL_REL
        print(f"  [{'PASS' if ok else 'FAIL'}] {label}: n={len(samples)}, max_rel_err={err:.3e}")
        if not ok:
            failures.append(f"{label}: max_rel_err={err:.3e} >= {TOL_REL:.1e}")

    for typ in ("2", "3"):
        samples = find_series(rows, "Fx1", typ, "kFx1RateClkDiv", "0xc02bb030", "1", "-32")
        mismatches = [(v, w, src.allpass_rate(v)) for v, w in samples if w != src.allpass_rate(v)]
        ok = not mismatches
        print(f"  [{'PASS' if ok else 'FAIL'}] allpass_rate_t{typ}: n={len(samples)}, exact={ok}")
        if not ok:
            failures.append(f"allpass_rate_t{typ}: {len(mismatches)} mismatches")

    tone_cases = [
        ("Amp", "7", "kAmpTreble", "0xc04438d8", "2", "-27", "TONE_F", src.tone_shelf_gain),
        ("Amp", "7", "kAmpBass", "0xc04438d8", "2", "-32", "TONE_A", src.tone_shelf_gain),
        ("Amp", "7", "kAmpTreble", "0xc04438d8", "2", "-28", "TONE_E", src.tone_shelf_pole),
        ("Amp", "7", "kAmpBass", "0xc04438d8", "2", "-20", "TONE_BASS_A", src.tone_bass_smoother),
    ]
    for slot, typ, ident, lst, entry, ctx, label, table in tone_cases:
        samples = find_series(rows, slot, typ, ident, lst, entry, ctx)
        want = list(zip(src.tone_counts, table, strict=True))
        ok = samples == want
        print(f"  [{'PASS' if ok else 'FAIL'}] {label}: n={len(samples)}, exact_bits={ok}")
        if not ok:
            failures.append(f"{label}: mismatch vs fw_map.rs 13-node table")

    return failures


def check_reverb_amt(src: FwMapSource, csv_path: Path = REVERB_AMT_CSV) -> list[str]:
    max_wet_err = 0.0
    max_dry_err = 0.0
    max_pow_err = 0.0
    count = 0
    with csv_path.open(encoding="utf-8", newline="") as fh:
        for r in csv.DictReader(fh):
            v = int(r["value"])
            dw = f32(int(r["dry_word"]))
            ww = f32(int(r["wet_word"]))
            max_wet_err = max(max_wet_err, abs(src.reverb_send(float(v)) - ww))
            max_dry_err = max(max_dry_err, abs(src.reverb_dry(float(v)) - dw))
            max_pow_err = max(max_pow_err, abs(ww * ww + dw * dw - 1.0))
            count += 1

    failures: list[str] = []
    ok = (
        count == 128
        and max_wet_err < TOL_REVERB
        and max_dry_err < TOL_REVERB
        and max_pow_err < TOL_EQUAL_POWER
    )
    print(
        f"  [{'PASS' if ok else 'FAIL'}] reverb_amt: n={count}, "
        f"max_wet_err={max_wet_err:.3e}, max_dry_err={max_dry_err:.3e}, "
        f"max_pow_err={max_pow_err:.3e}"
    )
    if not ok:
        failures.append(
            f"reverb_amt: n={count}, wet={max_wet_err:.3e}, "
            f"dry={max_dry_err:.3e}, pow={max_pow_err:.3e}"
        )
    return failures


def check_small_id_laws(src: FwMapSource, csv_path: Path = SMALL_ID_CSV) -> list[str]:
    found: dict[str, tuple[int, ...]] = {}
    with csv_path.open(encoding="utf-8", newline="") as fh:
        for r in csv.DictReader(fh):
            if r["name"] == "Edt_Effects_kCmpResponse" and r["mode"] == "q16":
                found[r["dm_word"]] = tuple(int(w, 16) for w in r["words"].split())

    expected = {
        "0xb0148": src.cmp_attack_words,
        "0xb0149": (src.cmp_attack_right,),
        "0xb014a": src.cmp_release_words,
        "0xb014b": (src.cmp_release_right,),
    }
    failures: list[str] = []
    for dm, want in expected.items():
        got = found.get(dm)
        ok = got == want
        print(f"  [{'PASS' if ok else 'FAIL'}] kCmpResponse {dm}: match={ok}")
        if not ok:
            failures.append(f"kCmpResponse {dm}: got {got}, want {want}")
    return failures


def check_bank0(src: FwMapSource, path: Path) -> list[str]:
    data = path.read_bytes()
    failures: list[str] = []
    for off, want in src.bank0_cmp_offsets().items():
        got = struct.unpack_from("<I", data, off)[0]
        ok = got == want
        print(f"  [{'PASS' if ok else 'FAIL'}] bank0_CODE.bin[0x{off:X}]: match={ok}")
        if not ok:
            failures.append(f"bank0[0x{off:X}]: got 0x{got:08X}, want 0x{want:08X}")
    return failures


def check_boot_log(src: FwMapSource, path: Path) -> list[str]:
    boot_dm = src.boot_cmp_dm()
    seen: dict[str, set[int]] = {dm: set() for dm in boot_dm}
    with path.open(encoding="utf-8", errors="replace") as fh:
        for line in fh:
            if not any(dm in line.lower() for dm in boot_dm):
                continue
            rec = json.loads(line)
            dm = str(rec.get("dm", "")).lower()
            if dm in seen and "w2" in rec:
                seen[dm].add(int(rec["w2"], 16))
    failures: list[str] = []
    for dm, want in boot_dm.items():
        vals = seen[dm]
        ok = vals == {want}
        print(f"  [{'PASS' if ok else 'FAIL'}] boot_log DM({dm}): matches_arm_word={ok}")
        if not ok:
            failures.append(f"boot_log DM({dm}): got {vals}, want {{0x{want:08X}}}")
    return failures


def check_core1(src: FwMapSource, path: Path) -> list[str]:
    data = path.read_bytes()
    # Report exact float deltas between static SHARC init and ARM boot words (informational).
    for dm_hex, arm_word in src.boot_cmp_dm().items():
        addr = int(dm_hex, 16)
        init_word = struct.unpack_from("<I", data, 4 * addr)[0]
        delta = abs(f32(init_word) - f32(arm_word))
        print(f"  [INFO] core1 DM({dm_hex}) static_init_vs_arm_abs_err={delta:.3e}")
    return []


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--fw-map",
        type=Path,
        default=FW_MAP_RS,
        help="Path to crates/nord-core/src/fx/fw_map.rs",
    )
    parser.add_argument("--bank0", type=Path, help="Path to local bank0_CODE.bin")
    parser.add_argument("--boot-log", type=Path, help="Path to local boot_log.jsonl")
    parser.add_argument("--core1", type=Path, help="Path to local FX/core1_sram.bin")
    args = parser.parse_args(argv)

    if not args.fw_map.is_file():
        print(f"FAIL: missing fw_map.rs path: {args.fw_map}")
        return 1
    src = parse_fw_map_rs(args.fw_map)

    failures: list[str] = []
    print("check_fx_map_laws: fx-param-fits.csv")
    failures.extend(check_param_fits(src))
    print("check_fx_map_laws: fx-reverb-amt.csv")
    failures.extend(check_reverb_amt(src))
    print("check_fx_map_laws: fx-small-id-laws.csv")
    failures.extend(check_small_id_laws(src))

    for label, path, checker in (
        ("bank0_CODE.bin", args.bank0, check_bank0),
        ("boot_log.jsonl", args.boot_log, check_boot_log),
        ("FX/core1_sram.bin", args.core1, check_core1),
    ):
        if path is not None:
            if not path.is_file():
                failures.append(f"missing --{label.split('.')[0]} path: {path}")
                continue
            print(f"check_fx_map_laws: {label}")
            failures.extend(checker(src, path))

    if failures:
        print("FAILURES:")
        for msg in failures:
            print(f"  - {msg}")
        return 1
    print("OK: all checked fw_map.rs laws and constants match.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
