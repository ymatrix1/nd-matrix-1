#!/usr/bin/env python3
"""Verify promoted provenance markers in crates/nord-plugin/src/ and crates/nord-tools/src/.

Parses constants directly from the Rust source files (no duplicated truth tables) and checks
them against OS v1.66 ``bank0_CODE.bin`` (loaded at ``0xC000_0000``) and
``docs/research/arm-edit-params.csv``:

1. ``crates/nord-plugin/src/fx_sharing_params.rs``:
   ``SyncDivisionSel`` (17 non-Off variants) matches OS v1.66 ``RATIO_BITS`` at offset
   ``0x2B9A00`` (14 exact non-swing fractions, strictly decreasing; 3 swing entries hold
   ``0.29/0.145/0.0725`` whole notes, contrasting with the ``8/7, 4/7, 2/7`` placeholder in
   ``DELAY_SYNC_BEATS``) and ``DIVISION`` at ``0x2B9800`` covers ``0..=16``.
2. ``crates/nord-tools/src/bin/arm_sound_probe/watch.rs``:
   all 26 ``WATCH`` addresses lie inside ``bank0_CODE.bin``, the 14 entry prologues are
   ``stmdb sp!, {..., lr}``, loader dispatch matches ``MANAGER_VTABLE[0]`` at ``0xC02B_06D0``,
   the three ``select caller`` instructions are ARM ``BL`` targeting ``core select``,
   ``KIND_WORD`` / ``KIND_BYTE`` / ``INFO_FLAG`` match the low-12-bit instruction immediates at
   ``0xC00B_8998`` / ``0xC00B_8990`` / ``0xC00B_8784``, and both ``CAPTURE_PCS`` are unique
   function epilogues (``0xE8BD8FF0`` / ``0xE12FFF1E``) in their respective function spans.
3. ``crates/nord-tools/src/synth_usage/raw_bits.rs``:
   ``FIELDS`` widths match ``docs/research/arm-edit-params.csv`` (``w74``) and the firmware
   field-name strings exist in ``bank0_CODE.bin`` (with ``raw.smp_timbre`` explicitly checked
   as a 2-bit diagnostic read of a 1-bit CSV field).
4. ``crates/nord-tools/src/bin/sample_style_probe.rs``:
   ``SOUND_BASE`` / ``SOUND_STRIDE`` match ``synth_usage/raw_bits.rs``, and ``raw_octave``
   reads 4 bits matching ``Edt_Syn_kOctaveShift`` (``w74 = 4``).

No raw firmware bytes are emitted (D20/D128). Default missing firmware yields a clean SKIP
(exit 0); an explicit ``--firmware`` or ``--csv`` flag pointing to a missing file exits 2.
"""

from __future__ import annotations

import argparse
import csv
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FW = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
DEFAULT_CSV = ROOT / "docs" / "research" / "arm-edit-params.csv"

CODE_BASE = 0xC000_0000
MANAGER_VTABLE = 0xC02B_06D0
DIVISION_OFF = 0x2B_9800
RATIO_BITS_OFF = 0x2B_9A00

# Musical beat lengths (quarter note = 1) for SyncDivisionSel labels.
# Swing entries ("S") are checked against the firmware's 0.29 / 0.145 / 0.0725 whole notes.
EXPECTED_BEATS: dict[str, float] = {
    "1/2": 2.0,
    "1/4 D": 1.5,
    "1/2 T": 4.0 / 3.0,
    "1/4 S": 0.29 * 4.0,
    "1/4": 1.0,
    "1/8 D": 0.75,
    "1/4 T": 2.0 / 3.0,
    "1/8 S": 0.145 * 4.0,
    "1/8": 0.5,
    "1/16 D": 0.375,
    "1/8 T": 1.0 / 3.0,
    "1/16 S": 0.0725 * 4.0,
    "1/16": 0.25,
    "1/16 T": 1.0 / 6.0,
    "1/32": 0.125,
    "1/32 T": 1.0 / 12.0,
    "1/64": 0.0625,
}

PROLOGUE_LABELS = {
    "piano voice allocation",
    "serial send to the DSP (polls a GPIO bit)",
    "MIDI note-on handler (control: the note arrives)",
    "key object slot 3 (control: key object reached)",
    "library file read",
    "library directory lookup",
    "loader op 4 (reset pool, scan volumes)",
    "volume scan",
    "loader op 1 (load one file)",
    "core select(core, id, arg)",
    "key path DSP post (note on)",
    "piano voice start",
    "piano key event",
    "level method, class row 0xC02A1D20 (kind 4)",
}

# raw_bits.rs key -> (CSV parameter name, firmware string or None, diagnostic_extra_bits)
RAW_FIELD_MAP: dict[str, tuple[str, bytes | None, int]] = {
    "raw.pstick_enable": ("Edt_Syn_kPStickEnable", b"kPStickEnable", 0),
    "raw.pitch_stick_range": ("Edt_Syn_kPitchStickRange", b"kPitchStickRange", 0),
    "raw.kb_hold_layer": ("Edt_Syn_kKbdHoldEnableLayer", None, 0),
    "raw.smp_dynamic": ("Edt_Syn_kSmpDynamic", b"kSmpDynamic", 0),
    "raw.smp_timbre": ("Edt_Syn_kSmpTimbre", b"kSmpTimbre", 1),
}

EPILOGUE_WORDS = {0xE8BD_8FF0, 0xE12F_FF1E}


def _read_u32(fw: bytes, addr: int) -> int:
    off = addr - CODE_BASE
    if off < 0 or off + 4 > len(fw):
        raise ValueError(f"address {addr:#010x} out of bounds for image of size {len(fw):#x}")
    return struct.unpack_from("<I", fw, off)[0]


def _parse_int_const(src: str, name: str) -> int:
    m = re.search(rf"const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*(0x[0-9A-Fa-f_]+|\d+)\s*;", src)
    if not m:
        raise ValueError(f"constant {name} not found")
    return int(m.group(1).replace("_", ""), 0)


def parse_sync_divisions(src: str) -> list[str]:
    m = re.search(r"pub enum SyncDivisionSel\s*\{(.*?)\n\}", src, re.DOTALL)
    if not m:
        raise ValueError("SyncDivisionSel enum not found")
    labels = re.findall(r'#\[name\s*=\s*"([^"]+)"\]', m.group(1))
    return [lbl for lbl in labels if lbl != "Use Division"]


def parse_watch_entries(src: str) -> list[tuple[int, str]]:
    m = re.search(r"pub const WATCH\s*:[^=]+=\s*\[(.*?)\];", src, re.DOTALL)
    if not m:
        raise ValueError("WATCH table not found")
    entries: list[tuple[int, str]] = []
    for em in re.finditer(r"\(\s*(0x[0-9A-Fa-f_]+)\s*,\s*\"([^\"]+)\"\s*,?\s*\)", m.group(1)):
        entries.append((int(em.group(1).replace("_", ""), 16), em.group(2)))
    return entries


def parse_capture_pcs(src: str) -> list[int]:
    m = re.search(r"pub const CAPTURE_PCS\s*:[^=]+=\s*\[(.*?)\];", src, re.DOTALL)
    if not m:
        raise ValueError("CAPTURE_PCS not found")
    return [int(x.replace("_", ""), 16) for x in re.findall(r"0x[0-9A-Fa-f_]+", m.group(1))]


def parse_raw_fields(src: str) -> list[tuple[str, str, int, int, bool]]:
    m = re.search(r"const FIELDS\s*:[^=]+=\s*\[(.*?)\];", src, re.DOTALL)
    if not m:
        raise ValueError("FIELDS table not found")
    out: list[tuple[str, str, int, int, bool]] = []
    pat = r'\(\s*"([^"]+)"\s*,\s*\'([LS])\'\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*(true|false)\s*\)'
    for em in re.finditer(pat, m.group(1)):
        out.append(
            (em.group(1), em.group(2), int(em.group(3)), int(em.group(4)), em.group(5) == "true")
        )
    return out


def parse_raw_octave_bits(src: str) -> int:
    m = re.search(r"fn raw_octave\(.*?\n\}", src, re.DOTALL)
    if not m:
        raise ValueError("raw_octave function not found")
    bm = re.search(r"r\.read_bits\((\d+)\)", m.group(0))
    if not bm:
        raise ValueError("raw_octave read_bits call not found")
    return int(bm.group(1))


def load_csv_widths(csv_path: Path) -> dict[str, int]:
    widths: dict[str, int] = {}
    with csv_path.open(newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            parts = row["w70;w74;w78"].split(";")
            if len(parts) == 3:
                widths[row["name"]] = int(parts[1])
    return widths


def check_sync_divisions(root: Path, fw: bytes) -> list[str]:
    errors: list[str] = []
    src = (root / "crates/nord-plugin/src/fx_sharing_params.rs").read_text(encoding="utf-8")
    labels = parse_sync_divisions(src)
    if len(labels) != 17:
        return [f"fx_sharing_params.rs: expected 17 SyncDivisionSel divisions, found {len(labels)}"]
    if DIVISION_OFF + 128 * 4 > len(fw) or RATIO_BITS_OFF + 17 * 4 > len(fw):
        return ["bank0_CODE.bin: truncated before DIVISION/RATIO_BITS tables"]
    divs = struct.unpack_from("<128I", fw, DIVISION_OFF)
    if min(divs) != 0 or max(divs) != 16 or len(set(divs)) != 17:
        errors.append(
            f"DIVISION table at {DIVISION_OFF:#x}: unexpected range {min(divs)}..{max(divs)}"
        )
    ratios = struct.unpack_from("<17f", fw, RATIO_BITS_OFF)
    beats = [r * 4.0 for r in ratios]
    if not all(beats[i] > beats[i + 1] for i in range(16)):
        errors.append("RATIO_BITS at 0x2B9A00 is not strictly decreasing")
    for idx, (label, got_beats) in enumerate(zip(labels, beats)):
        exp = EXPECTED_BEATS.get(label)
        if exp is None:
            errors.append(f"SyncDivisionSel[{idx}]: unknown label {label!r}")
        elif abs(got_beats - exp) > 1e-5:
            errors.append(
                f"SyncDivisionSel[{idx}] {label!r}: "
                f"firmware beats={got_beats:.6f}, expected={exp:.6f}"
            )
    return errors


def check_arm_sound_probe(root: Path, fw: bytes) -> list[str]:
    errors: list[str] = []
    src = (root / "crates/nord-tools/src/bin/arm_sound_probe/watch.rs").read_text(encoding="utf-8")
    watch = parse_watch_entries(src)
    if len(watch) != 26:
        errors.append(f"watch.rs: expected 26 WATCH entries, found {len(watch)}")
    by_label = {label: pc for pc, label in watch}

    for pc, label in watch:
        try:
            word = _read_u32(fw, pc)
        except ValueError as e:
            errors.append(f"WATCH {label!r}: {e}")
            continue
        if label in PROLOGUE_LABELS and (word & 0xFFFF_4000) != 0xE92D_4000:
            errors.append(
                f"WATCH {pc:#010x} ({label}): expected stmdb sp!, {{..., lr}}, got {word:#010x}"
            )

    # Loader dispatch must match MANAGER_VTABLE[0].
    dispatch = by_label.get("loader dispatch(manager, op, ..)")
    if dispatch is None:
        errors.append("WATCH missing loader dispatch entry")
    else:
        try:
            vt0 = _read_u32(fw, MANAGER_VTABLE)
            if vt0 != dispatch:
                errors.append(
                    f"MANAGER_VTABLE[0] = {vt0:#010x}, WATCH loader dispatch = {dispatch:#010x}"
                )
        except ValueError as e:
            errors.append(str(e))

    # Three select callers must be ARM BL targeting core select.
    core_select = by_label.get("core select(core, id, arg)")
    if core_select is None:
        errors.append("WATCH missing core select entry")
    else:
        callers = [(pc, lbl) for pc, lbl in watch if lbl.startswith("select caller:")]
        if len(callers) != 3:
            errors.append(f"expected 3 select callers, found {len(callers)}")
        for pc, lbl in callers:
            try:
                w = _read_u32(fw, pc)
            except ValueError as e:
                errors.append(str(e))
                continue
            if (w & 0xFF00_0000) != 0xEB00_0000:
                errors.append(f"{lbl} at {pc:#010x}: expected ARM BL, got {w:#010x}")
                continue
            imm24 = w & 0x00FF_FFFF
            if imm24 & 0x80_0000:
                imm24 -= 0x100_0000
            target = (pc + 8 + (imm24 << 2)) & 0xFFFF_FFFF
            if target != core_select:
                errors.append(
                    f"{lbl} at {pc:#010x}: BL target {target:#010x} != {core_select:#010x}"
                )

    # Pool object offsets: INFO_FLAG (0xC00B8784), KIND_BYTE (0xC00B8990), KIND_WORD (0xC00B8998).
    try:
        kind_word = _parse_int_const(src, "KIND_WORD")
        kind_byte = _parse_int_const(src, "KIND_BYTE")
        info_flag = _parse_int_const(src, "INFO_FLAG")
        w_info = _read_u32(fw, 0xC00B_8784)
        w_kbyte = _read_u32(fw, 0xC00B_8990)
        w_kword = _read_u32(fw, 0xC00B_8998)
        if (w_info & 0xFFF) != (info_flag & 0xFFF):
            errors.append(
                f"INFO_FLAG low12 {info_flag & 0xFFF:#x} != "
                f"insn at 0xC00B8784 imm12 {w_info & 0xFFF:#x}"
            )
        if (w_kbyte & 0xFFF) != (kind_byte & 0xFFF):
            errors.append(
                f"KIND_BYTE low12 {kind_byte & 0xFFF:#x} != "
                f"insn at 0xC00B8990 imm12 {w_kbyte & 0xFFF:#x}"
            )
        if (w_kword & 0xFFF) != (kind_word & 0xFFF):
            errors.append(
                f"KIND_WORD low12 {kind_word & 0xFFF:#x} != "
                f"insn at 0xC00B8998 imm12 {w_kword & 0xFFF:#x}"
            )
    except ValueError as e:
        errors.append(str(e))

    # Single epilogue check for CAPTURE_PCS.
    capture_pcs = parse_capture_pcs(src)
    spans = [
        (
            "dir_lookup",
            by_label.get("library directory lookup"),
            by_label.get("firmware directory lookup return (r0=result)"),
        ),
        (
            "file_read",
            by_label.get("library file read"),
            by_label.get("firmware file read return (r0=result)"),
        ),
    ]
    for name, start, ret in spans:
        if start is None or ret is None:
            errors.append(f"WATCH missing start/return for {name}")
            continue
        if ret not in capture_pcs:
            errors.append(f"CAPTURE_PCS missing return site {ret:#010x} for {name}")
        try:
            epis = [a for a in range(start, ret + 4, 4) if _read_u32(fw, a) in EPILOGUE_WORDS]
        except ValueError as e:
            errors.append(str(e))
            continue
        if epis != [ret]:
            errors.append(
                f"{name} [{start:#010x}..={ret:#010x}]: expected single epilogue [{ret:#010x}], "
                f"found {[hex(x) for x in epis]}"
            )
    return errors


def check_raw_bits_and_style_probe(root: Path, fw: bytes, csv_widths: dict[str, int]) -> list[str]:
    errors: list[str] = []
    raw_src = (root / "crates/nord-tools/src/synth_usage/raw_bits.rs").read_text(encoding="utf-8")
    style_src = (root / "crates/nord-tools/src/bin/sample_style_probe.rs").read_text(
        encoding="utf-8"
    )

    fields = parse_raw_fields(raw_src)
    if len(fields) != len(RAW_FIELD_MAP):
        errors.append(f"raw_bits.rs: expected {len(RAW_FIELD_MAP)} FIELDS, found {len(fields)}")
    for key, _blk, _off, width, _sample_only in fields:
        spec = RAW_FIELD_MAP.get(key)
        if spec is None:
            errors.append(f"raw_bits.rs: unexpected field {key!r}")
            continue
        csv_name, fw_str, extra = spec
        if csv_name not in csv_widths:
            errors.append(f"arm-edit-params.csv missing {csv_name}")
        elif width != csv_widths[csv_name] + extra:
            errors.append(
                f"raw_bits.rs {key}: width={width}, "
                f"expected csv({csv_name})={csv_widths[csv_name]} + {extra}"
            )
        if fw_str is not None and fw_str not in fw:
            errors.append(f"bank0_CODE.bin missing firmware field-name string {fw_str.decode()!r}")

    for const_name in ("SOUND_BASE", "SOUND_STRIDE"):
        a = _parse_int_const(raw_src, const_name)
        b = _parse_int_const(style_src, const_name)
        if a != b:
            errors.append(f"sample_style_probe.rs {const_name}={b} != raw_bits.rs {const_name}={a}")

    oct_bits = parse_raw_octave_bits(style_src)
    oct_csv = csv_widths.get("Edt_Syn_kOctaveShift")
    if oct_csv is None:
        errors.append("arm-edit-params.csv missing Edt_Syn_kOctaveShift")
    elif oct_bits != oct_csv:
        errors.append(f"sample_style_probe.rs raw_octave reads {oct_bits} bits != CSV {oct_csv}")

    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--firmware", type=Path, help="Path to OS v1.66 bank0_CODE.bin")
    ap.add_argument("--csv", type=Path, help="Path to docs/research/arm-edit-params.csv")
    ap.add_argument("--root", type=Path, default=ROOT, help="Repository root")
    args = ap.parse_args(argv)

    fw_path = (
        args.firmware
        if args.firmware is not None
        else args.root / "target/fw_unpacked/bank0_CODE.bin"
    )
    csv_path = args.csv if args.csv is not None else args.root / "docs/research/arm-edit-params.csv"

    if not fw_path.exists():
        if args.firmware is not None:
            print(f"ERROR: --firmware not found: {fw_path}", file=sys.stderr)
            return 2
        print(f"SKIP: firmware image absent ({fw_path})")
        return 0

    if not csv_path.exists():
        if args.csv is not None:
            print(f"ERROR: --csv not found: {csv_path}", file=sys.stderr)
            return 2
        print(f"SKIP: csv absent ({csv_path})")
        return 0

    fw = fw_path.read_bytes()
    csv_widths = load_csv_widths(csv_path)

    errors: list[str] = []
    errors.extend(check_sync_divisions(args.root, fw))
    errors.extend(check_arm_sound_probe(args.root, fw))
    errors.extend(check_raw_bits_and_style_probe(args.root, fw, csv_widths))

    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    print("OK: fx_sharing_params.rs SyncDivisionSel (17/17 ratios, 3 swing noted)")
    print("OK: arm_sound_probe/watch.rs WATCH (26/26), offsets (3/3), single epilogues (2/2)")
    print("OK: raw_bits.rs FIELDS (5/5, smp_timbre 2-vs-1 diagnostic) & sample_style_probe.rs")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
