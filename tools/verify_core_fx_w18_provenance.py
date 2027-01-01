#!/usr/bin/env python3
"""Verify Wave 18 ``nord-core`` FX provenance constants against CSVs and OS v1.66 binary.

Parses the checked constants from:
- ``crates/nord-core/src/fx/fw_map.rs``
- ``crates/nord-core/src/fx/mod.rs``
- ``crates/nord-core/src/fx/mod1_dynamic.rs``

The ``CMP_RESPONSE_*`` words and the image offsets cited for them are read from
``fw_map.rs``: each word must occur exactly once, at its cited offset. The closed
form laws and the ``reverb_mix`` / ``PUMP_PED_ON`` fractions are Python literals here.

No vendor bytes or disassembly are stored here (D20/D128). The image is ``--bank0``,
``NS4_BANK0_CODE``, ``NS4_ARM_CODE_166``, ``NS4_ARM_CODE`` or
``target/fw_unpacked/bank0_CODE.bin``. Without it the binary check prints ``SKIP`` and the
CSV checks still run. A missing ``--bank0`` or env path, or no image under
``NS4_REQUIRE_IMAGES=1``, exits non-zero.
"""

from __future__ import annotations

import argparse
import csv
import math
import os
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FW_MAP_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "fw_map.rs"
FX_MOD_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "mod.rs"
MOD1_DYN_RS = ROOT / "crates" / "nord-core" / "src" / "fx" / "mod1_dynamic.rs"
FX_PARAM_FITS = ROOT / "docs" / "research" / "data" / "fx-param-fits.csv"
FX_REVERB_AMT = ROOT / "docs" / "research" / "data" / "fx-reverb-amt.csv"
FX_SMALL_ID_LAWS = ROOT / "docs" / "research" / "data" / "fx-small-id-laws.csv"
DEFAULT_BANK0 = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
BANK0_ENV = ("NS4_BANK0_CODE", "NS4_ARM_CODE_166", "NS4_ARM_CODE")


def _u32_to_f32(word: int) -> float:
    return struct.unpack("<f", struct.pack("<I", word))[0]


def _hex_to_f32(text: str) -> float:
    return _u32_to_f32(int(text, 16))


def _strip_underscores(tok: str) -> str:
    return tok.replace("_", "")


def parse_u32_array(path: Path, name: str) -> list[int]:
    """Parse ``const NAME: [u32; N] = [0x..., ...];`` from a Rust file."""
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*\[u32;\s*\d+\]\s*=\s*\[([^\]]+)\]", text)
    if not m:
        raise ValueError(f"u32 array {name} not found in {path}")
    return [int(_strip_underscores(t), 16) for t in re.findall(r"0x[0-9a-fA-F_]+", m.group(1))]


def parse_i32_array(path: Path, name: str) -> list[int]:
    """Parse ``const NAME: [i32; N] = [...];`` from a Rust file."""
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*\[i32;\s*\d+\]\s*=\s*\[([^\]]+)\]", text)
    if not m:
        raise ValueError(f"i32 array {name} not found in {path}")
    return [int(_strip_underscores(t)) for t in re.findall(r"-?\d[\d_]*", m.group(1))]


def parse_f32_bits_array(path: Path, name: str) -> list[int]:
    """Parse ``const NAME: [f32; N] = [f32::from_bits(0x...), ...];`` from a Rust file."""
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*\[f32;\s*\d+\]\s*=\s*\[([^\]]+)\]", text)
    if not m:
        raise ValueError(f"f32 bits array {name} not found in {path}")
    return [
        int(_strip_underscores(t), 16)
        for t in re.findall(r"f32::from_bits\((0x[0-9a-fA-F_]+)\)", m.group(1))
    ]


def parse_fraction_field(path: Path, label: str) -> float:
    """Parse ``label: A / B`` or ``const label: f32 = A / B`` from a Rust file."""
    text = path.read_text(encoding="utf-8")
    m = re.search(
        rf"\b{re.escape(label)}(?:\s*:\s*f32\s*=|\s*:)\s*(\d+(?:\.\d+)?)\s*/\s*(\d+(?:\.\d+)?)",
        text,
    )
    if not m:
        raise ValueError(f"fraction field {label} not found in {path}")
    return float(m.group(1)) / float(m.group(2))


def parse_rust_pair_second_f32(path: Path, name: str) -> float:
    """Parse the second float element of ``const NAME: [f32; 2] = [..., X];``."""
    text = path.read_text(encoding="utf-8")
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\[f32;\s*2\]\s*=\s*\[[^,]+,\s*([0-9_.]+)\s*\]",
        text,
    )
    if not m:
        raise ValueError(f"pair constant {name} not found in {path}")
    return float(_strip_underscores(m.group(1)))


def parse_cited_offsets(path: Path, name: str) -> list[int]:
    """The two image offsets that the doc comment of ``const NAME`` cites."""
    text = path.read_text(encoding="utf-8")
    m = re.search(rf"((?:^///.*\n)+)pub const {re.escape(name)}\b", text, re.M)
    doc = re.sub(r"\n?^///\s?", " ", m.group(1), flags=re.M) if m else ""
    cited = re.search(r"`bank0_CODE\.bin` at `(0x[0-9A-Fa-f]+)`\s*/\s*`(0x[0-9A-Fa-f]+)`", doc)
    if not cited:
        raise ValueError(f"cited bank0_CODE.bin offsets of {name} not found in {path}")
    return [int(g, 16) for g in cited.groups()]


def verify_cmp_response_csv(fw_map_rs: Path, small_laws_csv: Path) -> list[str]:
    """Check ``CMP_RESPONSE_*`` and ``CMP_ATTACK``/``CMP_RELEASE`` against the small-id CSV."""
    errors: list[str] = []
    att = parse_u32_array(fw_map_rs, "CMP_RESPONSE_ATTACK_WORDS")
    rel = parse_u32_array(fw_map_rs, "CMP_RESPONSE_RELEASE_WORDS")
    att_r = parse_rust_pair_second_f32(fw_map_rs, "CMP_ATTACK")
    rel_r = parse_rust_pair_second_f32(fw_map_rs, "CMP_RELEASE")

    rows: dict[str, list[int]] = {}
    with small_laws_csv.open(encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            if r["id"] == "0x1ab" and r["mode"] == "q16":
                rows[r["dm_word"]] = [int(w, 16) for w in r["words"].split()]

    if rows.get("0xb0148") != att:
        errors.append(f"CMP_RESPONSE_ATTACK_WORDS mismatch: rs={att} csv={rows.get('0xb0148')}")
    if rows.get("0xb014a") != rel:
        errors.append(f"CMP_RESPONSE_RELEASE_WORDS mismatch: rs={rel} csv={rows.get('0xb014a')}")
    if rows.get("0xb0149") != [struct.unpack("<I", struct.pack("<f", att_r))[0]]:
        errors.append(f"CMP_ATTACK[1] mismatch: rs={att_r} csv={rows.get('0xb0149')}")
    if rows.get("0xb014b") != [struct.unpack("<I", struct.pack("<f", rel_r))[0]]:
        errors.append(f"CMP_RELEASE[1] mismatch: rs={rel_r} csv={rows.get('0xb014b')}")
    return errors


def verify_cmp_response_bank0(fw_map_rs: Path, bank0_path: Path) -> tuple[list[str], list[str]]:
    """Each ``CMP_RESPONSE_*`` word occurs once in ``bank0_CODE.bin``, at its cited offset."""
    errors: list[str] = []
    notes: list[str] = []
    data = bank0_path.read_bytes()
    checks = []
    for name in ("CMP_RESPONSE_ATTACK_WORDS", "CMP_RESPONSE_RELEASE_WORDS"):
        words = parse_u32_array(fw_map_rs, name)
        offsets = parse_cited_offsets(fw_map_rs, name)
        if len(words) != len(offsets):
            errors.append(f"{name}: {len(words)} words, {len(offsets)} cited offsets")
        checks += [(f"{name}[{i}]", w, o) for i, (w, o) in enumerate(zip(words, offsets))]
    for label, word, cited in checks:
        needle = struct.pack("<I", word)
        hits: list[int] = []
        pos = 0
        while True:
            idx = data.find(needle, pos)
            if idx < 0:
                break
            hits.append(idx)
            pos = idx + 1
        offs = ", ".join(f"0x{h:06x}" for h in hits[:4]) or "none"
        if hits != [cited]:
            errors.append(
                f"{label}: want one hit at 0x{cited:06x}, got {len(hits)} at {offs} in {bank0_path}"
            )
        else:
            notes.append(f"{label} -> 1 hit at {offs}")
    return errors, notes


def verify_tone_tables_csv(fw_map_rs: Path, param_fits_csv: Path) -> list[str]:
    """Check the 13-node tone tables in ``fw_map.rs`` against ``fx-param-fits.csv``."""
    errors: list[str] = []
    counts = parse_i32_array(fw_map_rs, "TONE_COUNTS")
    shelf_gain = parse_f32_bits_array(fw_map_rs, "TONE_SHELF_GAIN")
    shelf_pole = parse_f32_bits_array(fw_map_rs, "TONE_SHELF_POLE_PIANO")
    bass_sm = parse_f32_bits_array(fw_map_rs, "TONE_BASS_SMOOTHER_PIANO")

    with param_fits_csv.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))

    checks = (
        ("Edt_Effects_kAmpTreble", -27, "piano+synth", shelf_gain, "TONE_SHELF_GAIN(treble)"),
        ("Edt_Effects_kAmpBass", -32, "piano+synth", shelf_gain, "TONE_SHELF_GAIN(bass)"),
        ("Edt_Effects_kAmpTreble", -28, "piano", shelf_pole, "TONE_SHELF_POLE_PIANO"),
        ("Edt_Effects_kAmpBass", -20, "piano", bass_sm, "TONE_BASS_SMOOTHER_PIANO"),
    )
    for pid, ctx, kinds, arr, label in checks:
        matches = [
            r
            for r in rows
            if r["slot"] == "Amp"
            and r["type"] == "0"
            and r["id"] == pid
            and r["list"] == "0xc04438d8"
            and int(r["ctx"]) == ctx
            and r["kinds"] == kinds
        ]
        if not matches:
            errors.append(f"{label}: series missing in {param_fits_csv}")
            continue
        pairs = {
            int(k): int(v, 16) for k, v in (p.split(":") for p in matches[0]["samples"].split(";"))
        }
        bad = [(c, hex(w), hex(pairs.get(c, -1))) for c, w in zip(counts, arr) if pairs.get(c) != w]
        if bad or len(counts) != len(arr):
            errors.append(f"{label}: mismatch {bad} (len {len(counts)} vs {len(arr)})")
    return errors


def verify_reverb_amt_csv(reverb_amt_csv: Path) -> tuple[list[str], list[str]]:
    """Verify the closed-form reverb send/dry law against all 128 CSV rows."""
    errors: list[str] = []
    wet_err = 0.0
    dry_err = 0.0
    count = 0
    with reverb_amt_csv.open(encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            count += 1
            v = float(r["value"])
            wet_got = _u32_to_f32(int(r["wet_word"]))
            dry_got = _u32_to_f32(int(r["dry_word"]))
            w = 1.0 if v >= 127.0 else (v / 128.0) ** 2 * (2.0 - v / 128.0)
            d = math.sqrt(max(0.0, 1.0 - w * w))
            wet_err = max(wet_err, abs(w - wet_got))
            dry_err = max(dry_err, abs(d - dry_got))
    if count != 128 or wet_err > 2e-7 or dry_err > 2e-7:
        errors.append(
            f"reverb_amt mismatch: rows={count} wet_err={wet_err:.3e} dry_err={dry_err:.3e}"
        )
    return errors, [f"fx-reverb-amt ({count} rows): wet_err={wet_err:.3e}, dry_err={dry_err:.3e}"]


def verify_closed_forms_csv(param_fits_csv: Path) -> tuple[list[str], list[str]]:
    """Verify closed-form FX parameter laws and report the known FLAM c[-26] divergence."""
    errors: list[str] = []
    notes: list[str] = []
    with param_fits_csv.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))

    laws = (
        ("Dly", "Edt_Effects_kDlyMix", -27, lambda v: min(1.0, (v / 64.0) ** 2), "delay_send"),
        ("Dly", "Edt_Effects_kDlyMix", 4, lambda v: min(1.0, (2.0 - v / 64.0) ** 2), "delay_dry"),
        ("Dly", "Edt_Effects_kDlyFbkAmt", -25, lambda v: v / 127.0, "delay_feedback(-25)"),
        ("Cmp", "Edt_Effects_kCmpAmt", -27, lambda v: -36.0 * v / 127.0, "cmp_threshold"),
        ("Cmp", "Edt_Effects_kCmpAmt", -28, lambda v: 1.0 + 5.72 * (v / 127.0) ** 2, "cmp_makeup"),
        ("Amp", "Edt_Effects_kAmpDrive", -32, lambda v: v / 127.0, "amp_drive_target"),
    )
    for slot, pid, ctx, fn, name in laws:
        max_err = 0.0
        n_pts = 0
        for r in rows:
            if r["slot"] == slot and r["id"] == pid and int(r["ctx"]) == ctx:
                for pair in r["samples"].split(";"):
                    k, h = pair.split(":")
                    max_err = max(max_err, abs(fn(float(k)) - _hex_to_f32(h)))
                    n_pts += 1
        if n_pts == 0 or max_err > 2e-6:
            errors.append(f"{name}: pts={n_pts} max_err={max_err:.3e}")
        else:
            notes.append(f"{name}: {n_pts} pts, max_abs_err={max_err:.3e}")

    # Documented divergence: Dly t=8/t=9 (FLAM) lower left feedback c[-26]
    flam_errs: dict[str, float] = {}
    for r in rows:
        if r["slot"] == "Dly" and r["id"] == "Edt_Effects_kDlyFbkAmt" and int(r["ctx"]) == -26:
            e = max(
                abs(float(k) / 127.0 - _hex_to_f32(h))
                for k, h in (p.split(":") for p in r["samples"].split(";"))
            )
            if e > 1e-6:
                flam_errs[f"t={r['type']}"] = e
    if flam_errs:
        desc = ", ".join(f"{k}:{v:.6f}" for k, v in sorted(flam_errs.items()))
        notes.append(f"KNOWN DIVERGENCE delay_feedback(-26) FLAM: {desc}")
    return errors, notes


def verify_mod_and_dyn_constants(fx_mod_rs: Path, mod1_dyn_rs: Path) -> list[str]:
    """Verify boot-word and pedal-threshold fractions from ``mod.rs`` and ``mod1_dynamic.rs``."""
    errors: list[str] = []
    reverb_mix = parse_fraction_field(fx_mod_rs, "reverb_mix")
    pump_on = parse_fraction_field(mod1_dyn_rs, "PUMP_PED_ON")
    if abs(reverb_mix - 38.0 / 127.0) > 1e-9:
        errors.append(f"reverb_mix default mismatch: {reverb_mix}")
    if abs(pump_on - 64.0 / 127.0) > 1e-9:
        errors.append(f"PUMP_PED_ON mismatch: {pump_on}")
    return errors


def resolve_bank0(explicit: Path | None) -> tuple[Path, bool]:
    """The image path and whether the caller named it (flag or environment)."""
    if explicit is not None:
        return explicit, True
    for name in BANK0_ENV:
        env = os.environ.get(name, "").strip()
        if env:
            return Path(env), True
    return DEFAULT_BANK0, False


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fw-map-rs", type=Path, default=FW_MAP_RS)
    parser.add_argument("--fx-mod-rs", type=Path, default=FX_MOD_RS)
    parser.add_argument("--mod1-dyn-rs", type=Path, default=MOD1_DYN_RS)
    parser.add_argument(
        "--bank0", type=Path, default=None, help="Explicit path to OS v1.66 bank0_CODE.bin"
    )
    args = parser.parse_args(argv)

    errors: list[str] = []
    notes: list[str] = []

    errors.extend(verify_cmp_response_csv(args.fw_map_rs, FX_SMALL_ID_LAWS))
    errors.extend(verify_tone_tables_csv(args.fw_map_rs, FX_PARAM_FITS))
    e_rvb, n_rvb = verify_reverb_amt_csv(FX_REVERB_AMT)
    errors.extend(e_rvb)
    notes.extend(n_rvb)
    e_law, n_law = verify_closed_forms_csv(FX_PARAM_FITS)
    errors.extend(e_law)
    notes.extend(n_law)
    errors.extend(verify_mod_and_dyn_constants(args.fx_mod_rs, args.mod1_dyn_rs))

    bank0_path, explicit = resolve_bank0(args.bank0)
    required = explicit or os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1"
    if required and not bank0_path.is_file():
        print(f"ERROR: bank0_CODE.bin not found: {bank0_path}", file=sys.stderr)
        return 1
    if bank0_path.is_file():
        e_bin, n_bin = verify_cmp_response_bank0(args.fw_map_rs, bank0_path)
        errors.extend(e_bin)
        notes.extend(n_bin)
    else:
        notes.append(f"SKIP: {bank0_path} not present (binary offset check skipped)")

    for note in notes:
        print(note)
    if errors:
        for err in errors:
            print(f"FAIL: {err}", file=sys.stderr)
        return 1
    print("OK: Wave 18 nord-core FX provenance checks passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
