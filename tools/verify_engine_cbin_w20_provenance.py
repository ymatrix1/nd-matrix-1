#!/usr/bin/env python3
"""Verify Wave 20 promoted provenance tags in `nord-core` engine and `cbin` files.

Parses every constant directly from the Rust source files (no duplicated Python literals) and
checks them against:
  - `docs/research/data/kb-zone-recall.csv` (`cbin/kb_zone.rs`)
  - `docs/research/arm-edit-params.csv` (`kb_zone.rs`, `organ_preset.rs`, `settings_file.rs`)
  - `docs/research/fx-mod-call-rate.md` (`engine/volume_smooth.rs`)
  - `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (`cbin/settings_file.rs`, `cbin/program_file.rs`,
    `cbin/organ_preset.rs`), skipping cleanly ONLY when the default backup path is absent and
    failing non-zero if an explicit `--ns4b` path is missing.

Usage:
    python tools/verify_engine_cbin_w20_provenance.py
    python tools/verify_engine_cbin_w20_provenance.py --ns4b "<backup>.ns4b"
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KB_ZONE_RS = ROOT / "crates/nord-core/src/cbin/kb_zone.rs"
ORGAN_PRESET_RS = ROOT / "crates/nord-core/src/cbin/organ_preset.rs"
SETTINGS_FILE_RS = ROOT / "crates/nord-core/src/cbin/settings_file.rs"
PROGRAM_FILE_RS = ROOT / "crates/nord-core/src/cbin/program_file.rs"
VOLUME_SMOOTH_RS = ROOT / "crates/nord-core/src/engine/volume_smooth.rs"

KB_ZONE_CSV = ROOT / "docs/research/data/kb-zone-recall.csv"
EDIT_PARAMS_CSV = ROOT / "docs/research/arm-edit-params.csv"
FX_MOD_CALL_RATE_MD = ROOT / "docs/research/fx-mod-call-rate.md"

DEFAULT_NS4B = ROOT / ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"
CBIN_HEADER_LEN = 48
ORGAN_SECTION_OFFSET = 45
ORGAN_BLOCK_LEN = 135


@dataclass(frozen=True)
class OrganSustainSpec:
    base_a: int
    base_b: int
    sustain_rel_bit: int
    test_bit_a: int
    test_bit_b: int


@dataclass(frozen=True)
class SettingsSpec:
    payload_len: int
    block_tag: int
    schema: int


@dataclass(frozen=True)
class LiveSpec:
    bank_index: int
    uses_slot_location: bool
    sets_live_kind: bool


def _parse_int(token: str) -> int:
    return int(token.replace("_", ""), 0)


def parse_kb_zone_fields(rs_path: Path) -> list[tuple[int, int, int]]:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(
        r"pub\(super\)\s+const\s+FIELDS\s*:\s*\[\(usize,\s*usize,\s*usize\);\s*LAYER_COUNT\]\s*=\s*\[(.*?)\];",
        text,
        re.S,
    )
    if not m:
        raise ValueError(f"FIELDS array not found in {rs_path}")
    tuples = re.findall(r"\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)", m.group(1))
    if len(tuples) != 7:
        raise ValueError(f"expected 7 FIELDS tuples in {rs_path}, got {len(tuples)}")
    return [(int(a), int(b), int(c)) for a, b, c in tuples]


def parse_organ_sustain_spec(rs_path: Path) -> OrganSustainSpec:
    text = rs_path.read_text(encoding="utf-8")
    bases = re.findall(r"unpack_organ_layer_block\(&mut r,\s*(\d+)\)", text)
    if len(bases) != 2:
        raise ValueError(f"expected 2 unpack_organ_layer_block calls in {rs_path}, got {bases}")
    base_a, base_b = int(bases[0]), int(bases[1])

    m_oct = re.search(
        r"r\.set_bit_pos\(base\s*\+\s*(\d+)\)\?;\s*"
        r"let\s+octave\s*=\s*decode_signed\(r\.read_bits\((\d+)\)\?,\s*\d+\).*?;"
        r"\s*let\s+sustain_enable\s*=\s*r\.read_bool\(\)\?;",
        text,
        re.S,
    )
    if not m_oct:
        raise ValueError(f"octave/sustain_enable layout not found in {rs_path}")
    sustain_rel_bit = int(m_oct.group(1)) + int(m_oct.group(2))

    m_doc_a = re.search(r"organ layer A bit `\+(\d+)` = `(\d+)`", text)
    m_doc_b = re.search(r"organ layer B bit `\+(\d+)` = `(\d+)`", text)
    if not m_doc_a or not m_doc_b:
        raise ValueError(f"sustain_enable doc bit comments not found in {rs_path}")
    return OrganSustainSpec(
        base_a=base_a,
        base_b=base_b,
        sustain_rel_bit=sustain_rel_bit,
        test_bit_a=int(m_doc_a.group(2)),
        test_bit_b=int(m_doc_b.group(2)),
    )


def parse_settings_spec(rs_path: Path) -> SettingsSpec:
    text = rs_path.read_text(encoding="utf-8")
    m_len = re.search(r"const\s+PAYLOAD_LEN:\s*usize\s*=\s*(0x[0-9A-Fa-f_]+|\d+);", text)
    m_tag = re.search(r"const\s+BLOCK_TAG:\s*u8\s*=\s*(0x[0-9A-Fa-f_]+|\d+);", text)
    m_schema = re.search(r"const\s+SCHEMA:\s*u16\s*=\s*(0x[0-9A-Fa-f_]+|\d+);", text)
    if not (m_len and m_tag and m_schema):
        raise ValueError(f"PAYLOAD_LEN/BLOCK_TAG/SCHEMA missing in {rs_path}")
    return SettingsSpec(
        payload_len=_parse_int(m_len.group(1)),
        block_tag=_parse_int(m_tag.group(1)),
        schema=_parse_int(m_schema.group(1)),
    )


def parse_live_spec(rs_path: Path) -> LiveSpec:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(
        r"pub\s+fn\s+to_live_cbin_file\(&self,\s*slot:\s*u16\)\s*->\s*Result<CbinFile,\s*CbinError>\s*\{(.*?)\}",
        text,
        re.S,
    )
    if not m:
        raise ValueError(f"to_live_cbin_file not found in {rs_path}")
    body = m.group(1)
    m_call = re.search(r"self\.to_cbin_file\(\s*(\d+)\s*,\s*(\w+)\s*\)", body)
    if not m_call:
        raise ValueError(f"self.to_cbin_file(...) call not found in {rs_path}")
    return LiveSpec(
        bank_index=int(m_call.group(1)),
        uses_slot_location=m_call.group(2) == "slot",
        sets_live_kind="file.header.kind = CbinKind::Live;" in body,
    )


def parse_frames_per_pass(rs_path: Path) -> float:
    text = rs_path.read_text(encoding="utf-8")
    m = re.search(r"const\s+FRAMES_PER_PASS:\s*f32\s*=\s*([0-9.]+);", text)
    if not m:
        raise ValueError(f"FRAMES_PER_PASS not found in {rs_path}")
    return float(m.group(1))


def read_bit_msb(buf: bytes, bit_pos: int) -> int:
    return (buf[bit_pos // 8] >> (7 - (bit_pos % 8))) & 1


def verify_kb_zone(rs_path: Path, recall_csv: Path, edit_csv: Path) -> list[str]:
    errors: list[str] = []
    fields = parse_kb_zone_fields(rs_path)
    with recall_csv.open(newline="", encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f) if r["field"].endswith("_kb_zone")]
    if len(rows) != len(fields):
        return [f"kb_zone row count mismatch: csv={len(rows)} rs={len(fields)}"]

    edit_rows: dict[str, dict[str, str]] = {}
    with edit_csv.open(newline="", encoding="utf-8") as f:
        for row in csv.reader(f):
            if len(row) >= 8:
                edit_rows[row[3]] = {
                    "id": row[1].lower(),
                    "min": row[4],
                    "max": row[5],
                    "default": row[6],
                }

    expected_edit_names = [
        "Edt_Org_kKbZone",
        "Edt_Org_kKbZone",
        "Edt_Pno_kKbZone",
        "Edt_Pno_kKbZone",
        "Edt_Syn_kKbZone",
        "Edt_Syn_kKbZone",
        "Edt_Syn_kKbZone",
    ]
    for (sec, blk, fld), row, ename in zip(fields, rows, expected_edit_names, strict=True):
        if (sec, blk, fld) != (int(row["section"]), int(row["block_bit"]), int(row["field_bit"])):
            errors.append(f"kb_zone {row['field']} tuple mismatch: rs={(sec, blk, fld)}")
        if sec * 8 + blk + fld != int(row["bit"]):
            errors.append(f"kb_zone {row['field']} absolute bit mismatch")
        if row["match"] != "1" or row["written"] != row["recalled_values"]:
            errors.append(
                f"kb_zone {row['field']} recall mismatch: "
                f"written={row['written']} recalled={row['recalled_values']}"
            )
        er = edit_rows.get(ename)
        if not er or er["id"] != row["edit_id"].lower():
            errors.append(f"kb_zone edit id mismatch for {ename}: csv={row['edit_id']} table={er}")
    return errors


def verify_organ_sustain_table(rs_path: Path, edit_csv: Path) -> list[str]:
    errors: list[str] = []
    spec = parse_organ_sustain_spec(rs_path)
    if spec.base_a + spec.sustain_rel_bit != spec.test_bit_a:
        errors.append(
            f"organ_preset layer A sustain bit mismatch: "
            f"{spec.base_a}+{spec.sustain_rel_bit} != {spec.test_bit_a}"
        )
    if spec.base_b + spec.sustain_rel_bit != spec.test_bit_b:
        errors.append(
            f"organ_preset layer B sustain bit mismatch: "
            f"{spec.base_b}+{spec.sustain_rel_bit} != {spec.test_bit_b}"
        )
    found = None
    with edit_csv.open(newline="", encoding="utf-8") as f:
        for row in csv.reader(f):
            if len(row) >= 8 and row[3] == "Edt_Org_kSustainEnable":
                found = row
                break
    if not found:
        errors.append("Edt_Org_kSustainEnable missing from arm-edit-params.csv")
    elif found[1].lower() != "0x164" or found[7] != "1;1;0":
        errors.append(f"Edt_Org_kSustainEnable unexpected row: {found}")
    return errors


def verify_frames_per_pass(rs_path: Path, md_path: Path) -> list[str]:
    errors: list[str] = []
    fpp = parse_frames_per_pass(rs_path)
    text = md_path.read_text(encoding="utf-8")
    if "2 x block count" not in text:
        errors.append(f"missing '2 x block count' derivation in {md_path}")
    if "block count is 1 on organ and piano unit rows" not in text:
        errors.append(f"missing piano/organ block count 1 evidence in {md_path}")
    if abs(fpp - 2.0) != 0.0:
        errors.append(f"FRAMES_PER_PASS={fpp}, expected 2.0 from 2 x 1 frames per DSP pass")
    return errors


def verify_ns4b(
    ns4b_path: Path,
    settings_rs: Path,
    program_rs: Path,
    organ_rs: Path,
    edit_csv: Path,
) -> list[str]:
    errors: list[str] = []
    sspec = parse_settings_spec(settings_rs)
    lspec = parse_live_spec(program_rs)
    ospec = parse_organ_sustain_spec(organ_rs)

    with zipfile.ZipFile(ns4b_path) as z:
        # 1. Settings.ns4t layout
        settings_entries = [n for n in z.namelist() if n.endswith(".ns4t")]
        if not settings_entries:
            errors.append("no .ns4t entry in backup")
        else:
            raw = z.read(settings_entries[0])
            payload = raw[CBIN_HEADER_LEN:]
            schema_le = struct.unpack_from("<H", raw, 0x14)[0]
            if len(payload) != sspec.payload_len:
                errors.append(
                    f"settings payload len mismatch: rs={sspec.payload_len} file={len(payload)}"
                )
            if payload[0] != sspec.block_tag:
                errors.append(
                    f"settings BLOCK_TAG mismatch: rs={sspec.block_tag:#04x} file={payload[0]:#04x}"
                )
            if schema_le != sspec.schema:
                errors.append(
                    f"settings SCHEMA mismatch: rs={sspec.schema:#06x} file={schema_le:#06x}"
                )
            # Check Edt_Sys_kOrganTrigPoint bit 168 matches firmware default
            with edit_csv.open(newline="", encoding="utf-8") as f:
                trig_row = next(
                    (r for r in csv.reader(f) if len(r) >= 8 and r[3] == "Edt_Sys_kOrganTrigPoint"),
                    None,
                )
            if trig_row and read_bit_msb(payload, 168) != int(trig_row[6]):
                errors.append(f"Settings bit 168 != Edt_Sys_kOrganTrigPoint default {trig_row[6]}")

        # 2. Live slot headers (.ns4l)
        live_entries = sorted(n for n in z.namelist() if n.endswith(".ns4l"))
        if not live_entries:
            errors.append("no .ns4l entries in backup")
        elif not lspec.uses_slot_location or not lspec.sets_live_kind:
            errors.append("program_file.rs to_live_cbin_file does not set Live kind and slot")
        else:
            for name in live_entries:
                m_slot = re.search(r"Live (\d+)\.ns4l$", name)
                if not m_slot:
                    continue
                slot = int(m_slot.group(1))
                raw = z.read(name)
                kind = raw[8:12]
                bank = struct.unpack_from("<H", raw, 0x0C)[0]
                loc = struct.unpack_from("<H", raw, 0x0E)[0]
                schema_le = struct.unpack_from("<H", raw, 0x14)[0]
                if kind != b"ns4l":
                    errors.append(f"{name}: kind={kind!r}, expected b'ns4l'")
                if bank != lspec.bank_index:
                    errors.append(f"{name}: bank={bank}, rs={lspec.bank_index}")
                if loc != slot:
                    errors.append(f"{name}: loc={loc}, expected slot={slot}")
                if schema_le != 0x0139 or len(raw) != 868:
                    errors.append(f"{name}: unexpected len={len(raw)} schema={schema_le:#06x}")

        # 3. Organ sustain bit census (sanity cross-check on factory programs)
        progs = sorted(n for n in z.namelist() if n.endswith(".ns4p"))
        if progs:
            bit_a = ospec.base_a + ospec.sustain_rel_bit
            bit_b = ospec.base_b + ospec.sustain_rel_bit
            count_a = 0
            count_b = 0
            for name in progs:
                raw = z.read(name)
                org_start = CBIN_HEADER_LEN + ORGAN_SECTION_OFFSET
                org = raw[org_start : org_start + ORGAN_BLOCK_LEN]
                if len(org) < ORGAN_BLOCK_LEN:
                    continue
                count_a += read_bit_msb(org, bit_a)
                count_b += read_bit_msb(org, bit_b)
            if count_a == 0 and count_b == 0:
                errors.append(
                    f"organ sustain bits ({bit_a}, {bit_b}) are zero across "
                    f"all {len(progs)} programs"
                )
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--ns4b",
        type=Path,
        default=None,
        help=(
            "Path to Nord Stage 4 Factory Restore RevK v1.66.ns4b "
            "(fails non-zero if explicit path is missing)."
        ),
    )
    args = parser.parse_args(argv)

    errors: list[str] = []
    errors.extend(verify_kb_zone(KB_ZONE_RS, KB_ZONE_CSV, EDIT_PARAMS_CSV))
    errors.extend(verify_organ_sustain_table(ORGAN_PRESET_RS, EDIT_PARAMS_CSV))
    errors.extend(verify_frames_per_pass(VOLUME_SMOOTH_RS, FX_MOD_CALL_RATE_MD))

    if args.ns4b is not None:
        if not args.ns4b.is_file():
            print(f"FAIL: explicit --ns4b path not found: {args.ns4b}", file=sys.stderr)
            return 2
        errors.extend(
            verify_ns4b(
                args.ns4b, SETTINGS_FILE_RS, PROGRAM_FILE_RS, ORGAN_PRESET_RS, EDIT_PARAMS_CSV
            )
        )
        ns4b_status = f"checked ({args.ns4b.name})"
    elif DEFAULT_NS4B.is_file():
        errors.extend(
            verify_ns4b(
                DEFAULT_NS4B, SETTINGS_FILE_RS, PROGRAM_FILE_RS, ORGAN_PRESET_RS, EDIT_PARAMS_CSV
            )
        )
        ns4b_status = f"checked ({DEFAULT_NS4B.name})"
    else:
        ns4b_status = "SKIP (default .ns4b absent)"

    if errors:
        for err in errors:
            print(f"FAIL: {err}", file=sys.stderr)
        return 1

    print(
        f"OK: kb_zone (7/7), organ_preset sustain (2/2), volume_smooth FRAMES_PER_PASS (1/1), "
        f"ns4b={ns4b_status}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
