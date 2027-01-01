#!/usr/bin/env python3
"""Verify the Wave 20 provenance tags of the `nord-core` `cbin` files against OS v1.66 data.

Every tagged value is read from the Rust source:
  - `cbin/kb_zone.rs` `FIELDS`: program recall on the ARM (`arm_program_kb_zone.py`, layer rows).
  - `cbin/organ_preset.rs` sustain bits: program recall on the ARM (`arm_organ_sustped.py`).
  - `cbin/settings_file.rs` `PAYLOAD_LEN`, `BLOCK_TAG`, `SCHEMA`: the factory settings file.
  - `cbin/program_file.rs` `to_live_cbin_file`: kind, bank and slot of the 8 factory Live files.

The data is local and never committed: `bank0_CODE.bin` and `bank0_SRAM.bin` (`NS4_ARM_CODE`,
`NS4_ARM_SRAM`), the factory backup (`NS4_FACTORY_BACKUP` or `--ns4b`), and the `unicorn` and
`capstone` packages. A check without its data prints `SKIP`; with `NS4_REQUIRE_IMAGES=1` the exit
code is then 1.

    uv run --with unicorn --with capstone python tools/verify_engine_cbin_w20_provenance.py
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import re
import struct
import sys
import tempfile
import zipfile
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arm_organ_sustped as aos  # noqa: E402
import arm_program_kb_zone as akz  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SETTINGS_FILE_RS = ROOT / "crates/nord-core/src/cbin/settings_file.rs"
PROGRAM_FILE_RS = ROOT / "crates/nord-core/src/cbin/program_file.rs"

DEFAULT_NS4B = ROOT / ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"
DEFAULT_FW = ROOT / "target/fw_unpacked"
KB_PROGRAM = "Program/Bank A/12dB Sweep.ns4p"
ORGAN_PROGRAM = "Program/Bank C/B3 70s Rock.ns4p"
CBIN_HEADER_LEN = 48
LIVE_SLOTS = 8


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


def data_paths(ns4b: Path | None = None) -> tuple[Path, Path, Path]:
    """(ARM code, ARM SRAM, factory backup), with the env overrides of the gated runs."""
    env = os.environ
    return (
        Path(env.get("NS4_ARM_CODE") or DEFAULT_FW / "bank0_CODE.bin"),
        Path(env.get("NS4_ARM_SRAM") or DEFAULT_FW / "bank0_SRAM.bin"),
        ns4b or Path(env.get("NS4_FACTORY_BACKUP") or DEFAULT_NS4B),
    )


def missing_for_recall(code: Path, sram: Path, ns4b: Path) -> list[str]:
    missing = [str(p) for p in (code, sram, ns4b) if not p.is_file()]
    return missing + [
        f"python package {m}"
        for m in ("unicorn", "capstone")
        if importlib.util.find_spec(m) is None
    ]


def verify_recall(code: Path, sram: Path, ns4b: Path) -> list[str]:
    """Run the two ARM program recalls; both take their bit offsets from the Rust source."""
    errors: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        import make_program_eeprom as mpe

        eeprom, program = work / "eeprom.bin", work / "program.ns4p"
        mpe.main(["-", "-", str(eeprom)])
        with zipfile.ZipFile(ns4b) as z:
            program.write_bytes(z.read(ORGAN_PROGRAM))

        fields = akz.default_fields()
        ns = argparse.Namespace(
            image=code, sram=sram, eeprom=eeprom, ns4b=ns4b, program=KB_PROGRAM, ticks=300
        )
        rows = akz.check_results(akz.recall_fields(ns, fields), fields)
        for row in rows:
            if row["field"].endswith("_kb_zone") and not row["match"]:
                errors.append(
                    f"kb_zone {row['field']} at bit {row['bit']}: wrote {row['written']}, "
                    f"recalled {row['recalled_values'] or 'nothing'}"
                )
        ns = argparse.Namespace(image=code, sram=sram, eeprom=eeprom, program=program)
        if aos.run(ns):
            errors.append(f"organ sustain bits {aos.BITS}: ARM recall does not match")
    return errors


def verify_ns4b(ns4b_path: Path, settings_rs: Path, program_rs: Path) -> list[str]:
    errors: list[str] = []
    sspec = parse_settings_spec(settings_rs)
    lspec = parse_live_spec(program_rs)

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

        # 2. Live slot headers (.ns4l)
        live = {
            int(m.group(1)): n for n in z.namelist() if (m := re.search(r"Live (\d+)\.ns4l$", n))
        }
        if sorted(live) != list(range(LIVE_SLOTS)):
            errors.append(f"expected Live 0..{LIVE_SLOTS - 1}, found slots {sorted(live)}")
        if not lspec.uses_slot_location or not lspec.sets_live_kind:
            errors.append("program_file.rs to_live_cbin_file does not set Live kind and slot")
        for slot, name in sorted(live.items()):
            raw = z.read(name)
            kind = raw[8:12]
            bank = struct.unpack_from("<H", raw, 0x0C)[0]
            loc = struct.unpack_from("<H", raw, 0x0E)[0]
            if kind != b"ns4l":
                errors.append(f"{name}: kind={kind!r}, expected b'ns4l'")
            if bank != lspec.bank_index:
                errors.append(f"{name}: bank={bank}, rs={lspec.bank_index}")
            if loc != slot:
                errors.append(f"{name}: loc={loc}, expected slot={slot}")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--ns4b", type=Path, help="factory backup (must exist if given)")
    args = parser.parse_args(argv)
    if args.ns4b is not None and not args.ns4b.is_file():
        print(f"FAIL: explicit --ns4b path not found: {args.ns4b}", file=sys.stderr)
        return 2

    code, sram, ns4b = data_paths(args.ns4b)
    errors: list[str] = []
    skipped: list[str] = []
    checked: list[str] = []
    if ns4b.is_file():
        errors.extend(verify_ns4b(ns4b, SETTINGS_FILE_RS, PROGRAM_FILE_RS))
        checked.append("settings and live files")
    else:
        skipped.append(f"settings and live files: {ns4b} absent")
    if missing := missing_for_recall(code, sram, ns4b):
        skipped.append(f"kb_zone and organ sustain recall: {', '.join(missing)} absent")
    else:
        errors.extend(verify_recall(code, sram, ns4b))
        checked.append("kb_zone and organ sustain recall")

    for line in skipped:
        print(f"SKIP: {line}")
    for err in errors:
        print(f"FAIL: {err}", file=sys.stderr)
    if errors:
        return 1
    if skipped and os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1":
        print("FAIL: NS4_REQUIRE_IMAGES=1, but a check was skipped", file=sys.stderr)
        return 1
    if checked:
        print(f"OK: {'; '.join(checked)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
